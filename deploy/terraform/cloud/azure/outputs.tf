output "controller_url" {
  description = "Web console (self-signed certificate until you install your own). Sign-in details: ssh to the controller and run `sudo machinactl show-login`."
  value       = "https://${azurerm_public_ip.controller.ip_address}:5092"
}

output "controller_ssh" {
  value = "${var.admin_username}@${azurerm_public_ip.controller.ip_address}"
}

output "controller_private_ip" {
  value = azurerm_network_interface.controller.private_ip_address
}

output "agent_private_ips" {
  value = azurerm_network_interface.agent[*].private_ip_address
}

output "join_nodes_command" {
  description = "Run after apply (the controller needs about 5 minutes to finish booting). Mints one single-use token per node and sends it over SSH; no token is in custom data or Terraform state."
  value       = "scripts/cloud/join-nodes.sh --controller ${var.admin_username}@${azurerm_public_ip.controller.ip_address} --nodes ${join(",", [for ip in azurerm_network_interface.agent[*].private_ip_address : "${var.admin_username}@${ip}"])}"
}

output "destroy_note" {
  value = "terraform destroy removes the whole resource group contents created here, including the public IP and node disks (VM disks on them are lost)."
}
