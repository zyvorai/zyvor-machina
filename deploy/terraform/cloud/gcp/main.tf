# Machina on Google Cloud: one VPC network, one controller, N compute nodes. VALIDATED ONLY: never applied.
# COST: instances, disks and one static external address are billed while they exist. `terraform destroy` removes all.

provider "google" {
  project = var.project
  region  = var.region
  zone    = var.zone
}

locals {
  labels = merge({ "machina-managed" = "terraform" }, var.labels)
}

resource "google_compute_network" "this" {
  name                    = "${var.name}-net"
  auto_create_subnetworks = false
}

resource "google_compute_subnetwork" "this" {
  name          = "${var.name}-subnet"
  network       = google_compute_network.this.id
  region        = var.region
  ip_cidr_range = var.subnet_cidr
}

resource "google_compute_address" "controller" {
  name   = "${var.name}-controller"
  region = var.region
}

# ---- firewall: only what Machina needs. GCP rules are default-deny inbound, so these are the only openings. ----

resource "google_compute_firewall" "ssh" {
  name          = "${var.name}-ssh"
  network       = google_compute_network.this.name
  direction     = "INGRESS"
  source_ranges = var.ssh_cidrs
  target_tags   = ["machina-controller"]
  allow {
    protocol = "tcp"
    ports    = ["22"]
  }
}

resource "google_compute_firewall" "ui" {
  name          = "${var.name}-ui"
  network       = google_compute_network.this.name
  direction     = "INGRESS"
  source_ranges = var.ui_cidrs
  target_tags   = ["machina-controller"]
  allow {
    protocol = "tcp"
    ports    = ["5092"]
  }
}

resource "google_compute_firewall" "join_external" {
  count         = length(var.join_cidrs) > 0 ? 1 : 0
  name          = "${var.name}-join-external"
  network       = google_compute_network.this.name
  direction     = "INGRESS"
  source_ranges = var.join_cidrs
  target_tags   = ["machina-controller"]
  allow {
    protocol = "tcp"
    ports    = ["5094"]
  }
}

resource "google_compute_firewall" "join_from_agents" {
  name        = "${var.name}-join"
  network     = google_compute_network.this.name
  direction   = "INGRESS"
  source_tags = ["machina-agent"]
  target_tags = ["machina-controller"]
  allow {
    protocol = "tcp"
    ports    = ["5094"]
  }
}

resource "google_compute_firewall" "agent_from_controller" {
  name        = "${var.name}-agent-api"
  network     = google_compute_network.this.name
  direction   = "INGRESS"
  source_tags = ["machina-controller"]
  target_tags = ["machina-agent"]
  allow {
    protocol = "tcp"
    ports    = ["22", "50051-50052"]
  }
}

resource "google_compute_firewall" "agent_to_agent" {
  name        = "${var.name}-node-mesh"
  network     = google_compute_network.this.name
  direction   = "INGRESS"
  source_tags = ["machina-agent"]
  target_tags = ["machina-agent"]
  allow {
    protocol = "udp"
    ports    = ["51871"] # machina-wg overlay
  }
  allow {
    protocol = "tcp"
    ports    = ["4250", "49152-49215"] # policy mTLS, live migration data
  }
}

# ---- instances ----

data "google_compute_image" "ubuntu" {
  family  = "ubuntu-2404-lts-amd64"
  project = "ubuntu-os-cloud"
}

resource "google_compute_instance" "controller" {
  name         = "${var.name}-controller"
  machine_type = var.controller_machine_type
  zone         = var.zone
  tags         = ["machina-controller"]
  labels       = merge(local.labels, { "machina-role" = "controller" })

  boot_disk {
    initialize_params {
      image = data.google_compute_image.ubuntu.self_link
      size  = var.boot_disk_gb
      type  = "pd-balanced"
    }
  }

  network_interface {
    subnetwork = google_compute_subnetwork.this.id
    access_config {
      nat_ip = google_compute_address.controller.address
    }
  }

  metadata = {
    ssh-keys               = "${var.ssh_user}:${var.ssh_public_key}"
    block-project-ssh-keys = "true"
  }

  metadata_startup_script = templatefile("${path.module}/../common/controller-init.sh.tpl", {
    machina_version      = var.machina_version
    release_base_url     = var.release_base_url
    controller_public_ip = google_compute_address.controller.address
  })

  shielded_instance_config {
    enable_secure_boot          = true
    enable_vtpm                 = true
    enable_integrity_monitoring = true
  }

  # No service account scopes: the controller does not call Google APIs.
  service_account {
    scopes = []
  }
}

resource "google_compute_instance" "agent" {
  count            = var.agent_count
  name             = "${var.name}-node-${count.index + 1}"
  machine_type     = var.agent_machine_type
  zone             = var.zone
  min_cpu_platform = var.min_cpu_platform
  tags             = ["machina-agent"]
  labels           = merge(local.labels, { "machina-role" = "agent" })

  advanced_machine_features {
    enable_nested_virtualization = var.enable_nested_virtualization
  }

  boot_disk {
    initialize_params {
      image = data.google_compute_image.ubuntu.self_link
      size  = var.boot_disk_gb
      type  = "pd-balanced"
    }
  }

  network_interface {
    subnetwork = google_compute_subnetwork.this.id
    # No external address: nodes reach the internet through Cloud NAT below and the operator reaches them through the
    # controller (jump host).
  }

  metadata = {
    ssh-keys               = "${var.ssh_user}:${var.ssh_public_key}"
    block-project-ssh-keys = "true"
  }

  metadata_startup_script = file("${path.module}/../common/agent-init.sh.tpl")

  service_account {
    scopes = [] # nodes need no Google API access; an empty scope list also leaves guests nothing to steal via metadata
  }
}

resource "google_compute_disk" "images" {
  count = var.data_disk_gb > 0 ? var.agent_count : 0
  name  = "${var.name}-node-${count.index + 1}-images"
  zone  = var.zone
  size  = var.data_disk_gb
  type  = "pd-balanced"
}

resource "google_compute_attached_disk" "images" {
  count    = var.data_disk_gb > 0 ? var.agent_count : 0
  disk     = google_compute_disk.images[count.index].id
  instance = google_compute_instance.agent[count.index].id
}

resource "google_compute_router" "nat" {
  name    = "${var.name}-router"
  network = google_compute_network.this.id
  region  = var.region
}

resource "google_compute_router_nat" "nat" {
  name                               = "${var.name}-nat"
  router                             = google_compute_router.nat.name
  region                             = var.region
  nat_ip_allocate_option             = "AUTO_ONLY"
  source_subnetwork_ip_ranges_to_nat = "ALL_SUBNETWORKS_ALL_IP_RANGES"
}
