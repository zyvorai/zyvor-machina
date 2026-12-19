variable "location" {
  description = "Azure region, for example westeurope."
  type        = string
}

variable "zone" {
  description = "Availability zone number (\"1\", \"2\", \"3\") for every instance, or \"\" for no zone (regions without zones)."
  type        = string
  default     = "1"
}

variable "name" {
  type    = string
  default = "machina"
}

variable "vnet_cidr" {
  type    = string
  default = "10.60.0.0/16"
}

variable "subnet_cidr" {
  type    = string
  default = "10.60.1.0/24"
}

variable "ssh_cidrs" {
  description = "CIDRs allowed to reach SSH (22) on the controller. Required; 0.0.0.0/0, ::/0, * and Internet are refused."
  type        = list(string)
  validation {
    condition     = length(var.ssh_cidrs) > 0 && length(setintersection(var.ssh_cidrs, ["0.0.0.0/0", "::/0", "*", "Internet"])) == 0
    error_message = "ssh_cidrs must list at least one CIDR and must not be 0.0.0.0/0, ::/0, * or Internet."
  }
}

variable "ui_cidrs" {
  description = "CIDRs allowed to reach the web console (5092). Required; world-open values are refused."
  type        = list(string)
  validation {
    condition     = length(var.ui_cidrs) > 0 && length(setintersection(var.ui_cidrs, ["0.0.0.0/0", "::/0", "*", "Internet"])) == 0
    error_message = "ui_cidrs must list at least one CIDR and must not be 0.0.0.0/0, ::/0, * or Internet."
  }
}

variable "join_cidrs" {
  description = "Extra CIDRs (outside the VNet) allowed to reach the join listener (5094). Empty by default."
  type        = list(string)
  default     = []
  validation {
    condition     = length(setintersection(var.join_cidrs, ["0.0.0.0/0", "::/0", "*", "Internet"])) == 0
    error_message = "join_cidrs must not be world-open."
  }
}

variable "admin_username" {
  type    = string
  default = "machina"
}

variable "ssh_public_key" {
  description = "OpenSSH public key (contents). Password login is disabled."
  type        = string
}

variable "agent_count" {
  type    = number
  default = 1
}

variable "controller_vm_size" {
  description = "COST: billed per second while allocated."
  type        = string
  default     = "Standard_D2s_v5"
}

variable "agent_vm_size" {
  description = <<-EOT
    Compute node size. It must list "Nested Virtualization: Supported" in its series page's Feature support table
    (for example the Dsv5 page, updated 2026-07-27, does). Check the series page of any other size; nothing is claimed for
    sizes not read. COST: the default is not free; destroy when done.
  EOT
  type        = string
  default     = "Standard_D4s_v5"
}

variable "os_disk_gb" {
  type    = number
  default = 40
}

variable "data_disk_gb" {
  description = "Extra managed disk per node for VM images. 0 = none."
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

variable "tags" {
  type    = map(string)
  default = {}
}
