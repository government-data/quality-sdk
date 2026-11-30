locals {
  # The master's public address is its Elastic IP; the others' are their own.
  public_ip = {
    for name, m in aws_instance.machine :
    name => name == "master" ? aws_eip.master.public_ip : m.public_ip
  }
}

output "public_ips" {
  description = "Each machine's public address, the master's being its Elastic IP (SSH from ssh_cidr; the master's 443 from ssh_cidr, or from anywhere with web_open_to_internet)."
  value       = local.public_ip
}

output "master_eip" {
  description = "The master's Elastic IP: point the app domain's public A record here."
  value       = aws_eip.master.public_ip
}

output "private_ips" {
  description = "Each machine's address inside the VPC; the clusters resolve app_domain and the master's names (master_name, lakegate.<it>, trino.<it>) to the master's."
  value       = { for name, m in aws_instance.machine : name => m.private_ip }
}

output "ami" {
  description = "The Ubuntu 24.04 image they were started from."
  value       = aws_instance.machine["master"].ami
}

output "ssh" {
  description = "Log in to each machine as ubuntu."
  value       = { for name, ip in local.public_ip : name => "ssh ubuntu@${ip}" }
}
