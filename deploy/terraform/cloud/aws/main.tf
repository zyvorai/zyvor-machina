# Machina on AWS: one VPC, one controller, N compute nodes. VALIDATED ONLY (tofu/terraform validate): never applied.
# COST: instances, EBS volumes and one Elastic IP are billed while they exist. `terraform destroy` removes all of it.

provider "aws" {}

data "aws_ami" "ubuntu" {
  most_recent = true
  owners      = ["099720109477"] # Canonical
  filter {
    name   = "name"
    values = ["ubuntu/images/hvm-ssd-gp3/ubuntu-noble-24.04-amd64-server-*"]
  }
  filter {
    name   = "virtualization-type"
    values = ["hvm"]
  }
}

locals {
  tags = merge({ Name = var.name, "machina/managed" = "terraform" }, var.tags)
  # The nested-virtualization option is only valid for virtual types; .metal types already expose VT-x.
  agent_is_metal = endswith(var.agent_instance_type, ".metal") || strcontains(var.agent_instance_type, ".metal-")
}

resource "aws_vpc" "this" {
  cidr_block           = var.vpc_cidr
  enable_dns_support   = true
  enable_dns_hostnames = true
  tags                 = merge(local.tags, { Name = "${var.name}-vpc" })
}

resource "aws_internet_gateway" "this" {
  vpc_id = aws_vpc.this.id
  tags   = merge(local.tags, { Name = "${var.name}-igw" })
}

resource "aws_subnet" "this" {
  vpc_id            = aws_vpc.this.id
  cidr_block        = cidrsubnet(var.vpc_cidr, 8, 1)
  availability_zone = var.availability_zone
  tags              = merge(local.tags, { Name = "${var.name}-subnet" })
}

resource "aws_route_table" "this" {
  vpc_id = aws_vpc.this.id
  route {
    cidr_block = "0.0.0.0/0" # egress for package installs and the release download; ingress is the security group
    gateway_id = aws_internet_gateway.this.id
  }
  tags = merge(local.tags, { Name = "${var.name}-rt" })
}

resource "aws_route_table_association" "this" {
  subnet_id      = aws_subnet.this.id
  route_table_id = aws_route_table.this.id
}

# ---- security groups: only what Machina needs (see docs/cloud/README.md for the port table) ----

resource "aws_security_group" "controller" {
  name_prefix = "${var.name}-controller-"
  description = "Machina controller"
  vpc_id      = aws_vpc.this.id
  tags        = merge(local.tags, { Name = "${var.name}-controller" })
  lifecycle { create_before_destroy = true }
}

resource "aws_security_group" "agent" {
  name_prefix = "${var.name}-agent-"
  description = "Machina compute node"
  vpc_id      = aws_vpc.this.id
  tags        = merge(local.tags, { Name = "${var.name}-agent" })
  lifecycle { create_before_destroy = true }
}

resource "aws_vpc_security_group_ingress_rule" "ssh" {
  for_each          = toset(var.ssh_cidrs)
  security_group_id = aws_security_group.controller.id
  description       = "SSH from operators"
  ip_protocol       = "tcp"
  from_port         = 22
  to_port           = 22
  cidr_ipv4         = each.value
}

resource "aws_vpc_security_group_ingress_rule" "ui" {
  for_each          = toset(var.ui_cidrs)
  security_group_id = aws_security_group.controller.id
  description       = "Web console and daemon API"
  ip_protocol       = "tcp"
  from_port         = 5092
  to_port           = 5092
  cidr_ipv4         = each.value
}

resource "aws_vpc_security_group_ingress_rule" "join_external" {
  for_each          = toset(var.join_cidrs)
  security_group_id = aws_security_group.controller.id
  description       = "Join listener for nodes outside the VPC"
  ip_protocol       = "tcp"
  from_port         = 5094
  to_port           = 5094
  cidr_ipv4         = each.value
}

# Nodes reach the controller's join listener; the node-side SG is the source so nothing else in the VPC can.
resource "aws_vpc_security_group_ingress_rule" "join_from_agents" {
  security_group_id            = aws_security_group.controller.id
  description                  = "Join listener (5094) from compute nodes"
  ip_protocol                  = "tcp"
  from_port                    = 5094
  to_port                      = 5094
  referenced_security_group_id = aws_security_group.agent.id
}

# Controller -> agent gRPC (50051) and console proxy (50052).
resource "aws_vpc_security_group_ingress_rule" "agent_grpc" {
  security_group_id            = aws_security_group.agent.id
  description                  = "Agent gRPC and console from the controller"
  ip_protocol                  = "tcp"
  from_port                    = 50051
  to_port                      = 50052
  referenced_security_group_id = aws_security_group.controller.id
}

resource "aws_vpc_security_group_ingress_rule" "agent_ssh_from_controller" {
  security_group_id            = aws_security_group.agent.id
  description                  = "SSH from the controller (jump host for the join script)"
  ip_protocol                  = "tcp"
  from_port                    = 22
  to_port                      = 22
  referenced_security_group_id = aws_security_group.controller.id
}

# Node <-> node: WireGuard overlay (machina-wg, UDP 51871), cross-host policy mTLS (4250) and libvirt live migration
# (49152-49215). Only between nodes.
resource "aws_vpc_security_group_ingress_rule" "agent_wg" {
  security_group_id            = aws_security_group.agent.id
  description                  = "machina-wg overlay between nodes"
  ip_protocol                  = "udp"
  from_port                    = 51871
  to_port                      = 51871
  referenced_security_group_id = aws_security_group.agent.id
}

resource "aws_vpc_security_group_ingress_rule" "agent_policy_mtls" {
  security_group_id            = aws_security_group.agent.id
  description                  = "VM network policy mutual auth (bpfd) between nodes"
  ip_protocol                  = "tcp"
  from_port                    = 4250
  to_port                      = 4250
  referenced_security_group_id = aws_security_group.agent.id
}

resource "aws_vpc_security_group_ingress_rule" "agent_migration" {
  security_group_id            = aws_security_group.agent.id
  description                  = "libvirt live-migration data ports between nodes"
  ip_protocol                  = "tcp"
  from_port                    = 49152
  to_port                      = 49215
  referenced_security_group_id = aws_security_group.agent.id
}

resource "aws_vpc_security_group_egress_rule" "controller_all" {
  security_group_id = aws_security_group.controller.id
  ip_protocol       = "-1"
  cidr_ipv4         = "0.0.0.0/0"
}

resource "aws_vpc_security_group_egress_rule" "agent_all" {
  security_group_id = aws_security_group.agent.id
  ip_protocol       = "-1"
  cidr_ipv4         = "0.0.0.0/0"
}

# ---- instances ----

resource "aws_key_pair" "this" {
  key_name_prefix = "${var.name}-"
  public_key      = var.ssh_public_key
  tags            = local.tags
}

resource "aws_eip" "controller" {
  domain = "vpc"
  tags   = merge(local.tags, { Name = "${var.name}-controller" })
}

resource "aws_instance" "controller" {
  ami                    = data.aws_ami.ubuntu.id
  instance_type          = var.controller_instance_type
  subnet_id              = aws_subnet.this.id
  vpc_security_group_ids = [aws_security_group.controller.id]
  key_name               = aws_key_pair.this.key_name

  # IMDSv2 only, hop limit 1: nothing in a container or a guest NATed through the host can read the instance role's
  # credentials. The Machina agent needs no instance role at all.
  metadata_options {
    http_tokens                 = "required"
    http_put_response_hop_limit = 1
    http_endpoint               = "enabled"
  }

  root_block_device {
    volume_size = var.root_volume_gb
    volume_type = "gp3"
    encrypted   = true
  }

  user_data = templatefile("${path.module}/../common/controller-init.sh.tpl", {
    machina_version      = var.machina_version
    release_base_url     = var.release_base_url
    controller_public_ip = aws_eip.controller.public_ip
  })
  user_data_replace_on_change = false

  tags = merge(local.tags, { Name = "${var.name}-controller", "machina/role" = "controller" })
}

resource "aws_eip_association" "controller" {
  instance_id   = aws_instance.controller.id
  allocation_id = aws_eip.controller.id
}

resource "aws_instance" "agent" {
  count                  = var.agent_count
  ami                    = data.aws_ami.ubuntu.id
  instance_type          = var.agent_instance_type
  subnet_id              = aws_subnet.this.id
  vpc_security_group_ids = [aws_security_group.agent.id]
  key_name               = aws_key_pair.this.key_name

  dynamic "cpu_options" {
    for_each = (var.enable_nested_virtualization && !local.agent_is_metal) ? [1] : []
    content {
      nested_virtualization = "enabled"
    }
  }

  # Guests on the NATed libvirt network must not reach the instance metadata service (it would answer with this
  # instance's identity). Hop limit 1 makes the answer unreachable for forwarded traffic; docs/cloud/hardening.md.
  metadata_options {
    http_tokens                 = "required"
    http_put_response_hop_limit = 1
    http_endpoint               = "enabled"
  }

  root_block_device {
    volume_size = var.root_volume_gb
    volume_type = "gp3"
    encrypted   = true
  }

  user_data = file("${path.module}/../common/agent-init.sh.tpl")

  tags = merge(local.tags, { Name = "${var.name}-node-${count.index + 1}", "machina/role" = "agent" })
}

resource "aws_ebs_volume" "images" {
  count             = var.data_volume_gb > 0 ? var.agent_count : 0
  availability_zone = var.availability_zone
  size              = var.data_volume_gb
  type              = "gp3"
  encrypted         = true
  tags              = merge(local.tags, { Name = "${var.name}-node-${count.index + 1}-images" })
}

resource "aws_volume_attachment" "images" {
  count       = var.data_volume_gb > 0 ? var.agent_count : 0
  device_name = "/dev/sdf"
  volume_id   = aws_ebs_volume.images[count.index].id
  instance_id = aws_instance.agent[count.index].id
}
