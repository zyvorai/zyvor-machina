output "controller_url" {
  description = "Web console (self-signed certificate until you install your own). Sign-in details: ssh to the controller and run `sudo machinactl show-login`."
  value       = "https://${aws_eip.controller.public_ip}:5092"
}

output "controller_ssh" {
  value = "ubuntu@${aws_eip.controller.public_ip}"
}

output "controller_private_ip" {
  value = aws_instance.controller.private_ip
}

output "agent_private_ips" {
  value = aws_instance.agent[*].private_ip
}

output "join_nodes_command" {
  description = "Run this after apply (and after the controller finished booting, about 5 minutes) to join the nodes. It mints one single-use token per node and sends it over SSH; no token is ever in user-data or Terraform state."
  value       = "scripts/cloud/join-nodes.sh --controller ubuntu@${aws_eip.controller.public_ip} --nodes ${join(",", [for ip in aws_instance.agent[*].private_ip : "ubuntu@${ip}"])}"
}

output "destroy_note" {
  value = "terraform destroy removes everything created here, including the Elastic IP and EBS volumes (VM disks on them are lost). Remove joined hosts from the fleet first if you keep the controller elsewhere: machinactl host remove NAME."
}
