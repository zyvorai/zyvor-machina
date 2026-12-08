# Common workflows

## Create a VM and open its console

1. Press **New VM**.
2. Choose where it installs from (an image, a template or an ISO), a size and a network.
3. Watch the task finish, then open the VM from **Virtual Machines**.
4. Open **Console**, or connect with SSH.

## Protect a VM

1. Take a snapshot from the VM's page before a risky change.
2. Set up scheduled backups under **Ops** → Backups.
3. Restore once on a test VM, so that you know the backup works.

## Take a host out for maintenance

1. **Infra** → Hosts → the host.
2. Put it into maintenance mode and move its VMs elsewhere.
3. Do the work, then take it out of maintenance mode.

## Launch an instance in Fleet Cloud

1. **More** → Fleet Cloud → Create instance.
2. Choose an image, a flavor, a network, a key pair and security groups.
3. Add volumes or a load balancer if you need them.

## Move a VM in from elsewhere

1. Open `/platform/migration` and scan the source (vCenter, ESXi, OVF or VMDK).
2. Run the import.
3. Check the VM in **Virtual Machines**, boot it and test it before retiring the original.

## Check a new install

1. Sign in at `https://<host>:5092`.
2. Open `/system-check` and fix anything it reports.
3. Create a test VM, open its console, then delete it.

## Related

- [Getting Started](getting-started.md)
- [Using the Dashboard](using-the-dashboard.md)
- [Page-by-page guides](pages/README.md)
- [Admin basics](admin-basics.md)
