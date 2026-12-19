# Machina on Azure: one resource group, VNet, controller and N compute nodes. VALIDATED ONLY: never applied.
# COST: VMs, managed disks and one Standard public IP are billed while they exist. `terraform destroy` removes all.
# Provider credentials come from the environment (az login, ARM_* variables); the subscription from ARM_SUBSCRIPTION_ID.

provider "azurerm" {
  features {}
}

locals {
  tags  = merge({ "machina-managed" = "terraform" }, var.tags)
  zones = var.zone == "" ? null : [var.zone]
}

resource "azurerm_resource_group" "this" {
  name     = "${var.name}-rg"
  location = var.location
  tags     = local.tags
}

resource "azurerm_virtual_network" "this" {
  name                = "${var.name}-vnet"
  address_space       = [var.vnet_cidr]
  location            = azurerm_resource_group.this.location
  resource_group_name = azurerm_resource_group.this.name
  tags                = local.tags
}

resource "azurerm_subnet" "this" {
  name                 = "${var.name}-subnet"
  resource_group_name  = azurerm_resource_group.this.name
  virtual_network_name = azurerm_virtual_network.this.name
  address_prefixes     = [var.subnet_cidr]
}

# ---- network security groups: only what Machina needs. Azure's default rules allow all traffic inside the VNet, so the
# node/controller rules below are explicit deny-then-allow for the Machina ports; see docs/cloud/azure.md. ----

resource "azurerm_network_security_group" "controller" {
  name                = "${var.name}-controller"
  location            = azurerm_resource_group.this.location
  resource_group_name = azurerm_resource_group.this.name
  tags                = local.tags

  security_rule {
    name                       = "ssh"
    priority                   = 100
    direction                  = "Inbound"
    access                     = "Allow"
    protocol                   = "Tcp"
    source_port_range          = "*"
    destination_port_range     = "22"
    source_address_prefixes    = var.ssh_cidrs
    destination_address_prefix = "*"
  }

  security_rule {
    name                       = "console"
    priority                   = 110
    direction                  = "Inbound"
    access                     = "Allow"
    protocol                   = "Tcp"
    source_port_range          = "*"
    destination_port_range     = "5092"
    source_address_prefixes    = var.ui_cidrs
    destination_address_prefix = "*"
  }

  dynamic "security_rule" {
    for_each = length(var.join_cidrs) > 0 ? [1] : []
    content {
      name                       = "join-external"
      priority                   = 120
      direction                  = "Inbound"
      access                     = "Allow"
      protocol                   = "Tcp"
      source_port_range          = "*"
      destination_port_range     = "5094"
      source_address_prefixes    = var.join_cidrs
      destination_address_prefix = "*"
    }
  }

  security_rule {
    name                       = "join-from-nodes"
    priority                   = 130
    direction                  = "Inbound"
    access                     = "Allow"
    protocol                   = "Tcp"
    source_port_range          = "*"
    destination_port_range     = "5094"
    source_address_prefix      = var.subnet_cidr
    destination_address_prefix = "*"
  }
}

resource "azurerm_network_security_group" "agent" {
  name                = "${var.name}-agent"
  location            = azurerm_resource_group.this.location
  resource_group_name = azurerm_resource_group.this.name
  tags                = local.tags

  security_rule {
    name                       = "controller-api"
    priority                   = 100
    direction                  = "Inbound"
    access                     = "Allow"
    protocol                   = "Tcp"
    source_port_range          = "*"
    destination_port_ranges    = ["22", "50051-50052"]
    source_address_prefix      = var.subnet_cidr
    destination_address_prefix = "*"
  }

  security_rule {
    name                       = "wireguard-overlay"
    priority                   = 110
    direction                  = "Inbound"
    access                     = "Allow"
    protocol                   = "Udp"
    source_port_range          = "*"
    destination_port_range     = "51871"
    source_address_prefix      = var.subnet_cidr
    destination_address_prefix = "*"
  }

  security_rule {
    name                       = "policy-mtls-and-migration"
    priority                   = 120
    direction                  = "Inbound"
    access                     = "Allow"
    protocol                   = "Tcp"
    source_port_range          = "*"
    destination_port_ranges    = ["4250", "49152-49215"]
    source_address_prefix      = var.subnet_cidr
    destination_address_prefix = "*"
  }

  # Everything else from the VNet is refused (the platform default would allow it).
  security_rule {
    name                       = "deny-rest-of-vnet"
    priority                   = 4000
    direction                  = "Inbound"
    access                     = "Deny"
    protocol                   = "*"
    source_port_range          = "*"
    destination_port_range     = "*"
    source_address_prefix      = "VirtualNetwork"
    destination_address_prefix = "*"
  }
}

# ---- controller ----

resource "azurerm_public_ip" "controller" {
  name                = "${var.name}-controller"
  location            = azurerm_resource_group.this.location
  resource_group_name = azurerm_resource_group.this.name
  allocation_method   = "Static"
  sku                 = "Standard"
  zones               = local.zones
  tags                = local.tags
}

resource "azurerm_network_interface" "controller" {
  name                = "${var.name}-controller"
  location            = azurerm_resource_group.this.location
  resource_group_name = azurerm_resource_group.this.name
  tags                = local.tags

  ip_configuration {
    name                          = "primary"
    subnet_id                     = azurerm_subnet.this.id
    private_ip_address_allocation = "Dynamic"
    public_ip_address_id          = azurerm_public_ip.controller.id
  }
}

resource "azurerm_network_interface_security_group_association" "controller" {
  network_interface_id      = azurerm_network_interface.controller.id
  network_security_group_id = azurerm_network_security_group.controller.id
}

resource "azurerm_linux_virtual_machine" "controller" {
  name                  = "${var.name}-controller"
  location              = azurerm_resource_group.this.location
  resource_group_name   = azurerm_resource_group.this.name
  size                  = var.controller_vm_size
  zone                  = var.zone == "" ? null : var.zone
  admin_username        = var.admin_username
  network_interface_ids = [azurerm_network_interface.controller.id]
  tags                  = merge(local.tags, { "machina-role" = "controller" })

  disable_password_authentication = true
  admin_ssh_key {
    username   = var.admin_username
    public_key = var.ssh_public_key
  }

  os_disk {
    caching              = "ReadWrite"
    storage_account_type = "Premium_LRS"
    disk_size_gb         = var.os_disk_gb
  }

  source_image_reference {
    publisher = "Canonical"
    offer     = "ubuntu-24_04-lts"
    sku       = "server"
    version   = "latest"
  }

  # No managed identity: the controller calls no Azure APIs.
  custom_data = base64encode(templatefile("${path.module}/../common/controller-init.sh.tpl", {
    machina_version      = var.machina_version
    release_base_url     = var.release_base_url
    controller_public_ip = azurerm_public_ip.controller.ip_address
  }))
}

# ---- nodes ----

resource "azurerm_network_interface" "agent" {
  count               = var.agent_count
  name                = "${var.name}-node-${count.index + 1}"
  location            = azurerm_resource_group.this.location
  resource_group_name = azurerm_resource_group.this.name
  tags                = local.tags

  ip_configuration {
    name                          = "primary"
    subnet_id                     = azurerm_subnet.this.id
    private_ip_address_allocation = "Dynamic"
  }
}

resource "azurerm_network_interface_security_group_association" "agent" {
  count                     = var.agent_count
  network_interface_id      = azurerm_network_interface.agent[count.index].id
  network_security_group_id = azurerm_network_security_group.agent.id
}

resource "azurerm_linux_virtual_machine" "agent" {
  count                 = var.agent_count
  name                  = "${var.name}-node-${count.index + 1}"
  location              = azurerm_resource_group.this.location
  resource_group_name   = azurerm_resource_group.this.name
  size                  = var.agent_vm_size
  zone                  = var.zone == "" ? null : var.zone
  admin_username        = var.admin_username
  network_interface_ids = [azurerm_network_interface.agent[count.index].id]
  tags                  = merge(local.tags, { "machina-role" = "agent" })

  disable_password_authentication = true
  admin_ssh_key {
    username   = var.admin_username
    public_key = var.ssh_public_key
  }

  os_disk {
    caching              = "ReadWrite"
    storage_account_type = "Premium_LRS"
    disk_size_gb         = var.os_disk_gb
  }

  source_image_reference {
    publisher = "Canonical"
    offer     = "ubuntu-24_04-lts"
    sku       = "server"
    version   = "latest"
  }

  custom_data = base64encode(file("${path.module}/../common/agent-init.sh.tpl"))
}

resource "azurerm_managed_disk" "images" {
  count                = var.data_disk_gb > 0 ? var.agent_count : 0
  name                 = "${var.name}-node-${count.index + 1}-images"
  location             = azurerm_resource_group.this.location
  resource_group_name  = azurerm_resource_group.this.name
  storage_account_type = "Premium_LRS"
  create_option        = "Empty"
  disk_size_gb         = var.data_disk_gb
  zone                 = var.zone == "" ? null : var.zone
  tags                 = local.tags
}

resource "azurerm_virtual_machine_data_disk_attachment" "images" {
  count              = var.data_disk_gb > 0 ? var.agent_count : 0
  managed_disk_id    = azurerm_managed_disk.images[count.index].id
  virtual_machine_id = azurerm_linux_virtual_machine.agent[count.index].id
  lun                = 0
  caching            = "ReadOnly"
}
