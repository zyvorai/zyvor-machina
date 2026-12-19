output "controller_url" {
  description = "Web console (self-signed certificate until you install your own). Sign-in details: ssh to the controller and run `sudo machinactl show-login`."
  value       = "https://${google_compute_address.controller.address}:5092"
}

output "controller_ssh" {
  value = "${var.ssh_user}@${google_compute_address.controller.address}"
}

output "controller_private_ip" {
  value = google_compute_instance.controller.network_interface[0].network_ip
}

output "agent_private_ips" {
  value = google_compute_instance.agent[*].network_interface[0].network_ip
}

output "join_nodes_command" {
  description = "Run after apply (the controller needs about 5 minutes to finish booting). Mints one single-use token per node and sends it over SSH; no token is in metadata, startup scripts or Terraform state."
  value       = "scripts/cloud/join-nodes.sh --controller ${var.ssh_user}@${google_compute_address.controller.address} --nodes ${join(",", [for ip in google_compute_instance.agent[*].network_interface[0].network_ip : "${var.ssh_user}@${ip}"])}"
}

output "destroy_note" {
  value = "terraform destroy removes everything created here, including the static address and the node disks (VM disks on them are lost)."
}
