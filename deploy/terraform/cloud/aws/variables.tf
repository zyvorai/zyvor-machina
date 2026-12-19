variable "name" {
  description = "Prefix for every resource name."
  type        = string
  default     = "machina"
}

variable "vpc_cidr" {
  description = "Address range of the new VPC. Nodes and the controller live in one subnet of it."
  type        = string
  default     = "10.60.0.0/16"
}

variable "availability_zone" {
  description = "Zone for the subnet and every instance (one zone: the fleet shares a subnet)."
  type        = string
}

variable "ssh_cidrs" {
  description = "CIDRs allowed to reach SSH (22) on the controller. Required; 0.0.0.0/0 and ::/0 are refused."
  type        = list(string)
  validation {
    condition     = length(var.ssh_cidrs) > 0 && !contains(var.ssh_cidrs, "0.0.0.0/0") && !contains(var.ssh_cidrs, "::/0")
    error_message = "ssh_cidrs must list at least one CIDR and must not be 0.0.0.0/0 or ::/0."
  }
}

variable "ui_cidrs" {
  description = "CIDRs allowed to reach the web console (5092). Required; 0.0.0.0/0 and ::/0 are refused."
  type        = list(string)
  validation {
    condition     = length(var.ui_cidrs) > 0 && !contains(var.ui_cidrs, "0.0.0.0/0") && !contains(var.ui_cidrs, "::/0")
    error_message = "ui_cidrs must list at least one CIDR and must not be 0.0.0.0/0 or ::/0."
  }
}

variable "join_cidrs" {
  description = "Extra CIDRs (outside the VPC) allowed to reach the join listener (5094), for nodes in another network. Empty by default: nodes in the VPC need nothing."
  type        = list(string)
  default     = []
  validation {
    condition     = !contains(var.join_cidrs, "0.0.0.0/0") && !contains(var.join_cidrs, "::/0")
    error_message = "join_cidrs must not be 0.0.0.0/0 or ::/0."
  }
}

variable "ssh_public_key" {
  description = "OpenSSH public key (contents, not a path) installed for the instance user."
  type        = string
}

variable "agent_count" {
  description = "Number of compute nodes (machina-agent) besides the controller."
  type        = number
  default     = 1
}

variable "controller_instance_type" {
  description = "The controller does not run guests by default; a small type is enough. COST: billed per hour while it exists."
  type        = string
  default     = "t3.large"
}

variable "agent_instance_type" {
  description = <<-EOT
    Compute node type. Must expose hardware virtualization: a .metal type, or a virtual type that supports nested
    virtualization (see docs/cloud/readiness.md; list them with `aws ec2 describe-instance-types --filters
    Name=processor-info.supported-features,Values=nested-virtualization`). COST: the default is not free; destroy when done.
  EOT
  type        = string
  default     = "c8i.xlarge"
}

variable "enable_nested_virtualization" {
  description = "Set cpu_options.nested_virtualization = enabled on the nodes. Leave true for virtual types; the setting is omitted automatically for .metal types."
  type        = bool
  default     = true
}

variable "root_volume_gb" {
  type    = number
  default = 40
}

variable "data_volume_gb" {
  description = "Extra EBS volume per node for VM images (mounted by the join at /var/lib/libvirt/images only if you do it; see docs/cloud/aws.md). 0 = none."
  type        = number
  default     = 100
}

variable "machina_version" {
  description = "Release installed on the controller."
  type        = string
  default     = "0.5.3"
}

variable "release_base_url" {
  type    = string
  default = "https://github.com/zyvorai/zyvor-machina/releases/download"
}

variable "tags" {
  type    = map(string)
  default = {}
}
