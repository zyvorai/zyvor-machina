variable "project" {
  description = "GCP project id (the project must already exist and have billing; Compute Engine API enabled)."
  type        = string
}

variable "region" {
  type = string
}

variable "zone" {
  description = "Zone for every instance."
  type        = string
}

variable "name" {
  type    = string
  default = "machina"
}

variable "subnet_cidr" {
  type    = string
  default = "10.60.1.0/24"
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
  description = "Extra CIDRs (outside the subnet) allowed to reach the join listener (5094). Empty by default."
  type        = list(string)
  default     = []
  validation {
    condition     = !contains(var.join_cidrs, "0.0.0.0/0") && !contains(var.join_cidrs, "::/0")
    error_message = "join_cidrs must not be 0.0.0.0/0 or ::/0."
  }
}

variable "ssh_user" {
  type    = string
  default = "machina"
}

variable "ssh_public_key" {
  description = "OpenSSH public key (contents) for ssh_user, set as instance metadata."
  type        = string
}

variable "agent_count" {
  type    = number
  default = 1
}

variable "controller_machine_type" {
  description = "COST: billed per second (1 minute minimum) while the instance exists."
  type        = string
  default     = "e2-standard-2"
}

variable "agent_machine_type" {
  description = <<-EOT
    Compute node type. Nested virtualization is NOT available on E2, most memory-optimized series (M4/M4N excepted), Arm
    or AMD other than N4D (Google's nested virtualization overview, retrieved 2026-12-20). Intel needs Haswell or newer.
    COST: the default is not free; destroy when done.
  EOT
  type        = string
  default     = "n2-standard-4"
}

variable "min_cpu_platform" {
  description = "Minimum CPU platform for the nodes; Intel nested virtualization needs Haswell or newer."
  type        = string
  default     = "Intel Haswell"
}

variable "enable_nested_virtualization" {
  type    = bool
  default = true
}

variable "boot_disk_gb" {
  type    = number
  default = 40
}

variable "data_disk_gb" {
  description = "Extra persistent disk per node for VM images. 0 = none."
  type        = number
  default     = 100
}

variable "machina_version" {
  type    = string
  default = "0.5.3"
}

variable "release_base_url" {
  type    = string
  default = "https://github.com/zyvorai/zyvor-machina/releases/download"
}

variable "labels" {
  type    = map(string)
  default = {}
}
