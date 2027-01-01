// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

package provider

import (
	"context"
	"encoding/json"
	"fmt"
	"math"
	"net/url"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/hashicorp/terraform-plugin-framework/attr"
	"github.com/hashicorp/terraform-plugin-framework/diag"
	"github.com/hashicorp/terraform-plugin-framework/path"
	"github.com/hashicorp/terraform-plugin-framework/resource"
	"github.com/hashicorp/terraform-plugin-framework/resource/schema"
	"github.com/hashicorp/terraform-plugin-framework/resource/schema/int64planmodifier"
	"github.com/hashicorp/terraform-plugin-framework/resource/schema/planmodifier"
	"github.com/hashicorp/terraform-plugin-framework/resource/schema/stringplanmodifier"
	"github.com/hashicorp/terraform-plugin-framework/types"
	"github.com/zyvorai/zyvor-machina/sdk/go/machina"
)

var (
	_ resource.Resource                   = &vmResource{}
	_ resource.ResourceWithConfigure      = &vmResource{}
	_ resource.ResourceWithImportState    = &vmResource{}
	_ resource.ResourceWithModifyPlan     = &vmResource{}
	_ resource.ResourceWithValidateConfig = &vmResource{}
)

// How long to wait for the controller. Variables so the tests do not have to.
var (
	taskTimeout  = 30 * time.Minute // a task the controller accepted
	powerTimeout = 5 * time.Minute  // a guest reaching "running" or "shutoff"
	taskPoll     = 2 * time.Second
	statePoll    = 3 * time.Second
)

const (
	// rootDevice is the libvirt target the controller gives a machine's root disk (translate/src/domain_xml.rs).
	rootDevice = "vda"
	// configuredKey is the private state that remembers what the configuration last asked for, which tells a
	// changed configuration apart from a machine that was changed outside Terraform.
	configuredKey = "configured"
)

type asked struct {
	VCPUs  int64  `json:"vcpus"`
	Memory string `json:"memory"`
}

// NewVMResource is the machina_vm resource factory.
func NewVMResource() resource.Resource { return &vmResource{} }

type vmResource struct{ client *machina.Client }

type vmModel struct {
	ID            types.String `tfsdk:"id"`
	Name          types.String `tfsdk:"name"`
	Project       types.String `tfsdk:"project"`
	VCPUs         types.Int64  `tfsdk:"vcpus"`
	Memory        types.String `tfsdk:"memory"`
	DiskSize      types.String `tfsdk:"disk_size"`
	StorageClass  types.String `tfsdk:"storage_class"`
	Network       types.String `tfsdk:"network"`
	HostID        types.String `tfsdk:"host_id"`
	Tags          types.List   `tfsdk:"tags"`
	DesiredState  types.String `tfsdk:"desired_state"`
	ObservedState types.String `tfsdk:"observed_state"`
	GuestIP       types.String `tfsdk:"guest_ip"`
	// What a new machine is built from. The controller is never asked for these again, so they are not drift checked.
	Template      types.String `tfsdk:"template"`
	CloudInitUser types.String `tfsdk:"cloud_init_user"`
	SSHPublicKey  types.String `tfsdk:"ssh_public_key"`
	UserData      types.String `tfsdk:"user_data"`
}

// firstBoot pairs the attributes that only matter when a machine is built.
func firstBoot(a, b vmModel) []struct {
	name      string
	this, was types.String
} {
	return []struct {
		name      string
		this, was types.String
	}{
		{"template", a.Template, b.Template},
		{"cloud_init_user", a.CloudInitUser, b.CloudInitUser},
		{"ssh_public_key", a.SSHPublicKey, b.SSHPublicKey},
		{"user_data", a.UserData, b.UserData},
	}
}

func (r *vmResource) Metadata(_ context.Context, req resource.MetadataRequest, resp *resource.MetadataResponse) {
	resp.TypeName = req.ProviderTypeName + "_vm"
}

func (r *vmResource) Schema(_ context.Context, _ resource.SchemaRequest, resp *resource.SchemaResponse) {
	// An attribute the user left out keeps its prior value, and only a configured change replaces the machine.
	// Without this, any edit (even stopping it) would mark these unknown and replace the machine.
	// vcpus, memory, disk_size and host_id are decided in ModifyPlan.
	keep := []planmodifier.String{stringplanmodifier.UseStateForUnknown()}
	replace := []planmodifier.String{stringplanmodifier.RequiresReplace()}
	placed := []planmodifier.String{stringplanmodifier.UseStateForUnknown(), stringplanmodifier.RequiresReplaceIfConfigured()}
	named := []planmodifier.String{stringplanmodifier.UseStateForUnknown(), replaceIfDifferent()}
	resp.Schema = schema.Schema{
		Description: "A virtual machine. Changing its name, project, vcpus, memory, storage class or network replaces it; " +
			"`desired_state`, `tags` and a larger `disk_size` are applied in place. `template` and the cloud-init settings cannot " +
			"change on an existing machine. The provider never asks for disk files to be deleted.",
		Attributes: map[string]schema.Attribute{
			"id":      schema.StringAttribute{Computed: true, PlanModifiers: keep},
			"name":    schema.StringAttribute{Required: true, PlanModifiers: replace, Description: "Machine name (unique)."},
			"project": schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: placed, Description: "Project to create it in."},
			"vcpus": schema.Int64Attribute{Optional: true, Computed: true, Description: "vCPU cores, at least 1 (default 1). Changing it replaces the machine.",
				PlanModifiers: []planmodifier.Int64{int64planmodifier.UseStateForUnknown()}},
			"memory":         schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: keep, Description: "Memory, e.g. \"4Gi\" (default 2Gi). Changing it replaces the machine."},
			"disk_size":      schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: keep, Description: "Root disk size in whole GiB, e.g. \"40Gi\" (default 20Gi). Can only grow, on a running machine."},
			"storage_class":  schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: named, Description: "Storage class (default silver)."},
			"network":        schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: named, Description: "Network name (default \"default\")."},
			"host_id":        schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: keep, Description: "Host to create it on; omit to let the scheduler place it. Terraform never moves a machine."},
			"tags":           schema.ListAttribute{Optional: true, ElementType: types.StringType, Description: "Free-form tags."},
			"desired_state":  schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: keep, Description: "\"running\" (default) or \"stopped\"."},
			"observed_state": schema.StringAttribute{Computed: true, Description: "What the hypervisor reports."},
			"guest_ip":       schema.StringAttribute{Computed: true, Description: "Guest IP once the agent reports it."},
			"template": schema.StringAttribute{Optional: true, Description: "OS image the root disk is copied from, \"name@version\" or \"name\" (see the machina_templates data source). " +
				"Omit for a blank disk. Used only when the machine is created; creating is refused if a disk of this name is left on a host."},
			"cloud_init_user": schema.StringAttribute{Optional: true, Description: "Login user cloud-init creates on first boot (default \"ubuntu\" when another cloud-init setting is given)."},
			"ssh_public_key":  schema.StringAttribute{Optional: true, Description: "SSH public key for that user."},
			"user_data": schema.StringAttribute{Optional: true, Sensitive: true, Description: "cloud-init user data (a #cloud-config document or a script), at most 16 KiB. " +
				"Kept in the Terraform state and stored by the controller as written."},
		},
	}
}

// replaceIfDifferent replaces the machine when a configured value differs from the recorded one. An imported machine
// has no recorded storage class or network (the controller does not report them), so the first configured value is
// taken on trust rather than replacing the machine to enforce it.
func replaceIfDifferent() planmodifier.String {
	const desc = "Changing this value replaces the machine."
	return stringplanmodifier.RequiresReplaceIf(func(_ context.Context, req planmodifier.StringRequest, resp *stringplanmodifier.RequiresReplaceIfFuncResponse) {
		if req.ConfigValue.IsNull() {
			return
		}
		if req.StateValue.IsNull() {
			notVerified(&resp.Diagnostics, req.Path)
			return
		}
		resp.RequiresReplace = !req.ConfigValue.Equal(req.StateValue)
	}, desc, desc)
}

func notVerified(d *diag.Diagnostics, at path.Path) {
	d.AddAttributeWarning(at, "Value not verified",
		"The controller does not report this for an existing machine, so it is recorded as written and nothing is changed.")
}

// ── sizes ───────────────────────────────────────────────────────────────────

// memoryMiB reads a memory size the way the controller does (parse_memory_mib): "2Gi", "1.5G", "2048Mi" or a
// plain number of MiB. "Ki" and "Ti" are also accepted and converted.
func memoryMiB(s string) (int64, bool) { return sizeMiB(s, 1) }

// diskGiB reads a disk size the way the controller does (parse_size_gib), where a plain number is GiB.
func diskGiB(s string) (int64, bool) {
	mib, ok := sizeMiB(s, 1024)
	return mib / 1024, ok && mib%1024 == 0
}

// maxMiB (1 EiB) keeps the arithmetic far from overflow.
const maxMiB = 1 << 40

func sizeMiB(s string, plain float64) (int64, bool) {
	s = strings.TrimSpace(s)
	mul, number := plain, s
	for _, u := range []struct {
		suffix string
		mib    float64
	}{{"Ki", 1.0 / 1024}, {"Mi", 1}, {"Gi", 1024}, {"Ti", 1024 * 1024}, {"G", 1024}} {
		if n, ok := strings.CutSuffix(s, u.suffix); ok {
			mul, number = u.mib, strings.TrimSpace(n)
			break
		}
	}
	v, err := strconv.ParseFloat(number, 64)
	mib := v * mul
	if err != nil || !(mib >= 1 && mib <= maxMiB) || mib != math.Trunc(mib) {
		return 0, false
	}
	return int64(mib), true
}

func sameMemory(a, b string) bool {
	x, okx := memoryMiB(a)
	y, oky := memoryMiB(b)
	if okx && oky {
		return x == y
	}
	return a == b
}

func known(v attr.Value) bool { return !v.IsNull() && !v.IsUnknown() }

// maxUserData is the controller's limit (spec/src/vm.rs MAX_USER_DATA_BYTES).
const maxUserData = 16 * 1024

// ── configuration and plan ──────────────────────────────────────────────────

func (r *vmResource) ValidateConfig(ctx context.Context, req resource.ValidateConfigRequest, resp *resource.ValidateConfigResponse) {
	var c vmModel
	resp.Diagnostics.Append(req.Config.Get(ctx, &c)...)
	if resp.Diagnostics.HasError() {
		return
	}
	bad := func(name, detail string) {
		resp.Diagnostics.AddAttributeError(path.Root(name), "Invalid "+name, detail)
	}
	if known(c.VCPUs) && c.VCPUs.ValueInt64() < 1 {
		bad("vcpus", "A machine needs at least 1 vCPU.")
	}
	if s := c.DesiredState.ValueString(); known(c.DesiredState) && s != "running" && s != "stopped" {
		bad("desired_state", fmt.Sprintf("Use \"running\" or \"stopped\", not %q.", s))
	}
	if known(c.Memory) {
		if _, ok := memoryMiB(c.Memory.ValueString()); !ok {
			bad("memory", fmt.Sprintf("%q is not a size such as \"2Gi\" or \"2048Mi\".", c.Memory.ValueString()))
		}
	}
	for _, a := range firstBoot(c, c) {
		if known(a.this) && strings.TrimSpace(a.this.ValueString()) == "" {
			bad(a.name, "Omit it instead of leaving it empty.")
		}
	}
	// Never quote user_data: it is secret.
	if d := c.UserData.ValueString(); known(c.UserData) {
		if len(d) > maxUserData {
			bad("user_data", fmt.Sprintf("It is %d bytes; the limit is %d.", len(d), maxUserData))
		}
		if strings.ContainsRune(d, 0) {
			bad("user_data", "It must not contain NUL bytes.")
		}
	}
	if known(c.DiskSize) {
		if _, ok := diskGiB(c.DiskSize.ValueString()); !ok {
			bad("disk_size", fmt.Sprintf("%q is not a whole number of GiB such as \"40Gi\".", c.DiskSize.ValueString()))
		}
	}
}

type privateState interface {
	GetKey(context.Context, string) ([]byte, diag.Diagnostics)
}

func lastConfigured(ctx context.Context, p privateState) (c asked, ok bool) {
	b, _ := p.GetKey(ctx, configuredKey)
	return c, len(b) > 0 && json.Unmarshal(b, &c) == nil
}

func (c asked) bytes() []byte {
	b, _ := json.Marshal(c)
	return b
}

func configuredFrom(m vmModel) []byte {
	return asked{VCPUs: m.VCPUs.ValueInt64(), Memory: m.Memory.ValueString()}.bytes()
}

// ModifyPlan decides what an edit does to an existing machine. It never plans a replacement for something that only
// changed outside Terraform or was only spelled differently, and it refuses changes that would silently not happen.
func (r *vmResource) ModifyPlan(ctx context.Context, req resource.ModifyPlanRequest, resp *resource.ModifyPlanResponse) {
	if req.State.Raw.IsNull() || req.Plan.Raw.IsNull() {
		return // create or destroy
	}
	var config, plan, state vmModel
	resp.Diagnostics.Append(req.Config.Get(ctx, &config)...)
	resp.Diagnostics.Append(resp.Plan.Get(ctx, &plan)...)
	resp.Diagnostics.Append(req.State.Get(ctx, &state)...)
	if resp.Diagnostics.HasError() {
		return
	}
	last, hasLast := lastConfigured(ctx, req.Private)
	drifted := func(name, want, have string) {
		resp.Diagnostics.AddAttributeWarning(path.Root(name), "Changed outside Terraform",
			fmt.Sprintf("%s is %s in the configuration, but the machine now has %s. It is left as it is. "+
				"Set %s to match, or use -replace to rebuild the machine.", name, want, have, name))
	}
	replacing := !plan.Name.Equal(state.Name)
	sameName := !replacing
	for _, p := range [][2]types.String{{config.Project, state.Project}, {config.StorageClass, state.StorageClass}, {config.Network, state.Network}} {
		if !p[0].IsNull() && !p[1].IsNull() && !p[0].Equal(p[1]) {
			replacing = true
		}
	}
	replace := func(name string) {
		replacing = true
		resp.RequiresReplace = append(resp.RequiresReplace, path.Root(name))
	}

	switch {
	case config.VCPUs.IsNull() || config.VCPUs.Equal(state.VCPUs):
	case known(config.VCPUs) && hasLast && config.VCPUs.ValueInt64() == last.VCPUs:
		drifted("vcpus", strconv.FormatInt(last.VCPUs, 10), strconv.FormatInt(state.VCPUs.ValueInt64(), 10))
		plan.VCPUs = state.VCPUs
	default:
		replace("vcpus")
	}

	switch {
	case config.Memory.IsNull():
	case known(config.Memory) && sameMemory(config.Memory.ValueString(), state.Memory.ValueString()):
		plan.Memory = state.Memory
	case known(config.Memory) && hasLast && sameMemory(config.Memory.ValueString(), last.Memory):
		drifted("memory", config.Memory.ValueString(), state.Memory.ValueString())
		plan.Memory = state.Memory
	default:
		replace("memory")
	}

	moved := known(config.HostID) && known(state.HostID) && !config.HostID.Equal(state.HostID)
	if moved {
		resp.Diagnostics.AddAttributeWarning(path.Root("host_id"), "The machine is on another host",
			fmt.Sprintf("host_id is %s, but the machine runs on %s. Terraform does not move or replace a machine for this. "+
				"Migrate it in Machina, or set host_id to match.", config.HostID.ValueString(), state.HostID.ValueString()))
		plan.HostID = state.HostID
	}
	if moved && replacing && sameName {
		resp.Diagnostics.AddAttributeError(path.Root("host_id"), "Replacement would leave the disk behind",
			fmt.Sprintf("This change replaces the machine, whose disk is on %s, but host_id would create it on %s with another disk. "+
				"Set host_id to %[1]s first.", state.HostID.ValueString(), config.HostID.ValueString()))
	}

	r.planDisk(config, &plan, state, replacing, sameName, &resp.Diagnostics)
	if sameName {
		planFirstBoot(config, state, replacing, &resp.Diagnostics)
	}

	unchanged := !replacing && plan.Project.Equal(state.Project) && plan.VCPUs.Equal(state.VCPUs) &&
		plan.Memory.Equal(state.Memory) && (plan.DiskSize.Equal(state.DiskSize) || config.DiskSize.IsNull()) &&
		(plan.StorageClass.Equal(state.StorageClass) || config.StorageClass.IsNull()) &&
		(plan.Network.Equal(state.Network) || config.Network.IsNull()) &&
		plan.HostID.Equal(state.HostID) && plan.Tags.Equal(state.Tags) && plan.DesiredState.Equal(state.DesiredState)
	for _, a := range firstBoot(plan, state) {
		unchanged = unchanged && a.this.Equal(a.was)
	}
	if unchanged {
		resp.Plan.Raw = req.State.Raw
		return
	}
	resp.Diagnostics.Append(resp.Plan.Set(ctx, plan)...)
}

// planFirstBoot handles the image and cloud-init settings of a machine that keeps its name. They cannot be applied to it,
// and replacing it would not apply them either: with a template the agent deletes the old disk (agent/src/libvirt_ops.rs
// apply_vm), and without one the old disk boots and cloud-init does not run again.
func planFirstBoot(config, state vmModel, replacing bool, d *diag.Diagnostics) {
	for _, a := range firstBoot(config, state) {
		switch {
		case a.this.IsNull():
		case a.was.IsNull():
			d.AddAttributeWarning(path.Root(a.name), "Not applied to an existing machine",
				a.name+" is only used when a machine is created. It is recorded as written and nothing is changed. "+
					"To build a machine with it, give the machine a new name.")
		case !a.this.IsUnknown() && !a.this.Equal(a.was):
			d.AddAttributeError(path.Root(a.name), a.name+" cannot change on an existing machine",
				"It is only used when a machine is created, and rebuilding under the same name would not apply it without "+
					"losing the disk. Set it back, or give the machine a new name (the old disk file is kept).")
		}
	}
	if replacing && !config.Template.IsNull() {
		d.AddAttributeError(path.Root("template"), "Replacement would erase the disk",
			"This change replaces the machine under the same name, and with a template set the host deletes its disk and "+
				"copies the image again. To keep the disk, remove template from the configuration for this change. "+
				"To start from the image, give the machine a new name.")
	}
}

// planDisk allows a disk to grow in place and refuses everything else: a replacement keeps the machine's disk file,
// and the new machine would boot it at its old size.
func (r *vmResource) planDisk(config vmModel, plan *vmModel, state vmModel, replacing, sameName bool, d *diag.Diagnostics) {
	at := path.Root("disk_size")
	if config.DiskSize.IsNull() || !sameName {
		return
	}
	if state.DiskSize.IsNull() {
		notVerified(d, at)
		return
	}
	old, okOld := diskGiB(state.DiskSize.ValueString())
	size, okNew := diskGiB(config.DiskSize.ValueString())
	if known(config.DiskSize) && okOld && okNew && old == size {
		plan.DiskSize = state.DiskSize
		return
	}
	switch {
	case replacing:
		d.AddAttributeError(at, "disk_size cannot change in a replacement",
			"Replacing a machine keeps its disk file, so the new machine would boot the old disk at its old size. "+
				"Apply the other change with the current disk_size, then grow the disk.")
	case !known(config.DiskSize) || !okOld || !okNew:
	case size < old:
		d.AddAttributeError(at, "A disk cannot shrink",
			fmt.Sprintf("The disk is %d GiB; it can only be made larger, not %d GiB.", old, size))
	default:
		running := slices.Contains([]string{"running", "paused", "blocked"}, state.ObservedState.ValueString())
		starting := plan.DesiredState.ValueString() == "running" && state.DesiredState.ValueString() != "running"
		if !running && !starting {
			d.AddAttributeError(at, "The disk of a stopped machine cannot grow",
				"The controller resizes the disk of a running machine only. Set desired_state = \"running\" first.")
		}
	}
}

func (r *vmResource) Configure(_ context.Context, req resource.ConfigureRequest, resp *resource.ConfigureResponse) {
	if req.ProviderData == nil {
		return
	}
	c, ok := req.ProviderData.(*machina.Client)
	if !ok {
		resp.Diagnostics.AddError("Unexpected provider data", fmt.Sprintf("got %T", req.ProviderData))
		return
	}
	r.client = c
}

// ── waiting ─────────────────────────────────────────────────────────────────

func (r *vmResource) waitTask(ctx context.Context, id string) error {
	ctx, cancel := context.WithTimeout(ctx, taskTimeout)
	defer cancel()
	_, err := r.client.WaitTask(ctx, id, taskPoll)
	return err
}

func reached(observed, target string) bool {
	if target == "shutoff" {
		return observed == "shutoff" || observed == "stopped"
	}
	return observed == target
}

func (r *vmResource) waitState(ctx context.Context, id, target string) (*machina.VM, error) {
	ctx, cancel := context.WithTimeout(ctx, powerTimeout)
	defer cancel()
	last := "unknown"
	for {
		vm, err := r.client.GetVM(ctx, id)
		if err == nil && reached(vm.ObservedState, target) {
			return vm, nil
		}
		if err == nil {
			last = vm.ObservedState
		} else if ctx.Err() == nil {
			return nil, err
		}
		select {
		case <-ctx.Done():
			return nil, fmt.Errorf("the machine is still %s, not %s: %w", last, target, ctx.Err())
		case <-time.After(statePoll):
		}
	}
}

// power starts or cleanly shuts down a machine and waits until it is there. It never forces the power off.
func (r *vmResource) power(ctx context.Context, id, action, target string) error {
	task, err := r.client.Power(ctx, id, action)
	if err != nil {
		return err
	}
	if err := r.waitTask(ctx, task.TaskID); err != nil {
		// The task can fail because the guest is already there.
		if vm, e := r.client.GetVM(ctx, id); e != nil || !reached(vm.ObservedState, target) {
			return err
		}
	}
	_, err = r.waitState(ctx, id, target)
	return err
}

// ── create, read, update, delete ────────────────────────────────────────────

func (r *vmResource) named(ctx context.Context, name string) ([]machina.VM, error) {
	all, err := r.client.ListVMs(ctx, "")
	return slices.DeleteFunc(all, func(v machina.VM) bool { return v.Name != name }), err
}

// findNew returns the machine of this name that was not there before the create request. Names are only unique
// within one inventory source, so a name alone could pick somebody else's machine.
func (r *vmResource) findNew(ctx context.Context, name string, before []machina.VM) (*machina.VM, error) {
	var err error
	for attempt := 0; attempt < 5; attempt++ {
		var now []machina.VM
		if now, err = r.named(ctx, name); err == nil {
			now = slices.DeleteFunc(now, func(v machina.VM) bool {
				return slices.ContainsFunc(before, func(b machina.VM) bool { return b.ID == v.ID })
			})
			if len(now) > 1 {
				now = slices.DeleteFunc(now, func(v machina.VM) bool { return v.InventorySource != "libvirt" })
			}
			if len(now) == 1 {
				return &now[0], nil
			}
			err = fmt.Errorf("%d new machines are called %q", len(now), name)
		}
		select {
		case <-ctx.Done():
			return nil, ctx.Err()
		case <-time.After(taskPoll):
		}
	}
	return nil, err
}

func (r *vmResource) Create(ctx context.Context, req resource.CreateRequest, resp *resource.CreateResponse) {
	var config, plan vmModel
	resp.Diagnostics.Append(req.Config.Get(ctx, &config)...)
	resp.Diagnostics.Append(req.Plan.Get(ctx, &plan)...)
	if resp.Diagnostics.HasError() {
		return
	}
	var tags []string
	if !plan.Tags.IsNull() {
		resp.Diagnostics.Append(plan.Tags.ElementsAs(ctx, &tags, false)...)
		if resp.Diagnostics.HasError() {
			return
		}
	}
	// Send sizes in the one form the controller is sure to read.
	memory, disk := "", ""
	if n, ok := memoryMiB(plan.Memory.ValueString()); ok {
		memory = fmt.Sprintf("%dMi", n)
	}
	if n, ok := diskGiB(plan.DiskSize.ValueString()); ok {
		disk = fmt.Sprintf("%dGi", n)
	}
	name := plan.Name.ValueString()
	if template := plan.Template.ValueString(); template != "" {
		if err := r.templateExists(ctx, template); err != nil {
			resp.Diagnostics.AddAttributeError(path.Root("template"), "Cannot use this template", err.Error())
			return
		}
		if err := r.noLeftoverDisk(ctx, name, plan.HostID.ValueString()); err != nil {
			resp.Diagnostics.AddAttributeError(path.Root("template"), "Not creating the machine: its disk could be erased", err.Error())
			return
		}
	}
	before, err := r.named(ctx, name)
	if err != nil {
		resp.Diagnostics.AddError("Listing machines failed", err.Error())
		return
	}
	task, err := r.client.CreateVM(ctx, machina.CreateVMRequest{
		Name: name, Project: plan.Project.ValueString(), VCPUs: int(plan.VCPUs.ValueInt64()),
		Memory: memory, DiskSize: disk, StorageClass: plan.StorageClass.ValueString(),
		Network: plan.Network.ValueString(), HostID: plan.HostID.ValueString(), Tags: tags, DesiredState: plan.DesiredState.ValueString(),
		Template: plan.Template.ValueString(),
		CloudInit: machina.CloudInit{User: plan.CloudInitUser.ValueString(), SSHPublicKey: plan.SSHPublicKey.ValueString(),
			UserData: plan.UserData.ValueString()},
	})
	if err != nil {
		resp.Diagnostics.AddError("Creating the machine failed", err.Error())
		return
	}
	// The controller does not report these back, so record the defaults the SDK sent.
	for _, d := range []struct {
		v   *types.String
		def string
	}{{&plan.DiskSize, "20Gi"}, {&plan.StorageClass, "silver"}, {&plan.Network, "default"}} {
		if d.v.IsUnknown() {
			*d.v = types.StringValue(d.def)
		}
	}
	// Record the machine as soon as it has an id: if anything below fails, Terraform still knows about it.
	record := func(vm *machina.VM) {
		fill(&plan, vm)
		resp.Diagnostics.Append(resp.State.Set(ctx, plan)...)
		resp.Diagnostics.Append(resp.Private.SetKey(ctx, configuredKey, configuredFrom(plan))...)
	}
	vm, findErr := r.findNew(ctx, name, before)
	if vm != nil {
		record(vm)
	}
	if err := r.waitTask(ctx, task.TaskID); err != nil {
		detail := err.Error()
		if vm == nil {
			detail += fmt.Sprintf("\nThe controller accepted the request for %q. If it lists the machine, import or delete it.", name)
		}
		resp.Diagnostics.AddError("The machine did not finish building", detail)
		return
	}
	if vm == nil {
		if vm, findErr = r.findNew(ctx, name, before); vm == nil {
			resp.Diagnostics.AddError("The machine was created but could not be found",
				fmt.Sprintf("Import it with terraform import: %v", findErr))
			return
		}
		record(vm)
	}
	if plan.DesiredState.ValueString() != "stopped" {
		if v, err := r.waitState(ctx, vm.ID, "running"); err == nil {
			vm = v
		} else {
			resp.Diagnostics.AddWarning("Machine is not running yet", err.Error())
		}
	} else if v, err := r.client.GetVM(ctx, vm.ID); err == nil {
		vm = v
	}
	record(vm)
}

func (r *vmResource) Read(ctx context.Context, req resource.ReadRequest, resp *resource.ReadResponse) {
	var state vmModel
	resp.Diagnostics.Append(req.State.Get(ctx, &state)...)
	if resp.Diagnostics.HasError() {
		return
	}
	vm, err := r.client.GetVM(ctx, state.ID.ValueString())
	if machina.IsNotFound(err) {
		resp.State.RemoveResource(ctx) // deleted outside Terraform
		return
	}
	if err != nil {
		resp.Diagnostics.AddError("Reading the machine failed", err.Error())
		return
	}
	// State written before this was recorded, or by an import: what is in state is what was asked for.
	if _, ok := lastConfigured(ctx, req.Private); !ok {
		was := asked{VCPUs: int64(vm.VCPUs), Memory: fmt.Sprintf("%dMi", vm.MemoryMiB)}
		if known(state.VCPUs) {
			was.VCPUs = state.VCPUs.ValueInt64()
		}
		if known(state.Memory) {
			was.Memory = state.Memory.ValueString()
		}
		resp.Diagnostics.Append(resp.Private.SetKey(ctx, configuredKey, was.bytes())...)
	}

	state.Name = types.StringValue(vm.Name)
	state.VCPUs = types.Int64Value(int64(vm.VCPUs))
	if vm.HostID != nil {
		state.HostID = types.StringValue(*vm.HostID)
	}
	if n, ok := memoryMiB(state.Memory.ValueString()); ok && n != vm.MemoryMiB {
		state.Memory = types.StringValue(fmt.Sprintf("%dMi", vm.MemoryMiB))
	}
	// Tags are only tracked when the configuration manages them; otherwise a plan would clear other people's.
	if !state.Tags.IsNull() {
		tags, d := types.ListValueFrom(ctx, types.StringType, append([]string{}, vm.Tags...))
		resp.Diagnostics.Append(d...)
		state.Tags = tags
	}
	// The controller records "stopped" before the shutdown runs. A guest still running is not stopped yet.
	desired := vm.DesiredState
	if desired == "stopped" && vm.ObservedState == "running" {
		desired = "running"
	}
	state.DesiredState = types.StringValue(desired)
	fill(&state, vm)
	resp.Diagnostics.Append(resp.State.Set(ctx, state)...)
}

// Update applies power state, tags and disk growth; everything else that changes replaces the machine.
func (r *vmResource) Update(ctx context.Context, req resource.UpdateRequest, resp *resource.UpdateResponse) {
	var config, plan, state vmModel
	resp.Diagnostics.Append(req.Config.Get(ctx, &config)...)
	resp.Diagnostics.Append(req.Plan.Get(ctx, &plan)...)
	resp.Diagnostics.Append(req.State.Get(ctx, &state)...)
	if resp.Diagnostics.HasError() {
		return
	}
	id := state.ID.ValueString()
	// done records a finished step, so that a later failure does not lose it.
	done := func(name string, v attr.Value) {
		resp.Diagnostics.Append(resp.State.SetAttribute(ctx, path.Root(name), v)...)
	}
	if !plan.Tags.Equal(state.Tags) {
		tags := []string{} // an empty list clears them
		if !plan.Tags.IsNull() {
			resp.Diagnostics.Append(plan.Tags.ElementsAs(ctx, &tags, false)...)
			if resp.Diagnostics.HasError() {
				return
			}
		}
		if err := r.client.Do(ctx, "PATCH", "/api/v1/vms/"+url.PathEscape(id), nil, map[string]any{"tags": tags}, nil); err != nil {
			resp.Diagnostics.AddError("Changing the tags failed", err.Error())
			return
		}
		done("tags", plan.Tags)
	}
	want := plan.DesiredState.ValueString()
	changePower := want != "" && want != state.DesiredState.ValueString()
	if changePower && want == "running" {
		if err := r.power(ctx, id, "start", "running"); err != nil {
			resp.Diagnostics.AddError("Starting the machine failed", err.Error())
			return
		}
		done("desired_state", plan.DesiredState)
	}
	old, okOld := diskGiB(state.DiskSize.ValueString())
	if size, ok := diskGiB(plan.DiskSize.ValueString()); ok && okOld && size != old {
		if size < old {
			resp.Diagnostics.AddError("A disk cannot shrink", fmt.Sprintf("The disk is %d GiB, not growing to %d GiB.", old, size))
			return
		}
		task, err := r.client.ResizeDisk(ctx, id, rootDevice, size)
		if err == nil {
			err = r.waitTask(ctx, task.TaskID)
		}
		if err != nil {
			resp.Diagnostics.AddError("Growing the disk failed", err.Error())
			return
		}
		done("disk_size", plan.DiskSize)
	}
	if changePower && want == "stopped" {
		if err := r.power(ctx, id, "shutdown", "shutoff"); err != nil {
			resp.Diagnostics.AddError("Shutting the machine down failed", err.Error())
			return
		}
	}
	vm, err := r.client.GetVM(ctx, id)
	if err != nil {
		resp.Diagnostics.AddError("Reading the machine failed", err.Error())
		return
	}
	plan.ID = state.ID
	fill(&plan, vm)
	resp.Diagnostics.Append(resp.State.Set(ctx, plan)...)
	// What the configuration asks for now; where it says nothing, what the machine has.
	was := asked{VCPUs: plan.VCPUs.ValueInt64(), Memory: plan.Memory.ValueString()}
	if known(config.VCPUs) {
		was.VCPUs = config.VCPUs.ValueInt64()
	}
	if known(config.Memory) {
		was.Memory = config.Memory.ValueString()
	}
	resp.Diagnostics.Append(resp.Private.SetKey(ctx, configuredKey, was.bytes())...)
}

// Delete removes the machine and leaves its disk files on the host: the provider never asks for their deletion,
// because it cannot tell a replacement from a destroy.
func (r *vmResource) Delete(ctx context.Context, req resource.DeleteRequest, resp *resource.DeleteResponse) {
	var state vmModel
	resp.Diagnostics.Append(req.State.Get(ctx, &state)...)
	if resp.Diagnostics.HasError() {
		return
	}
	id := state.ID.ValueString()
	task, err := r.client.DeleteVM(ctx, id)
	if machina.IsNotFound(err) {
		return
	}
	if err != nil {
		resp.Diagnostics.AddError("Deleting the machine failed", err.Error())
		return
	}
	if task.Status == "completed" {
		return // done already, with no task to poll (a machine missing from its host)
	}
	if err := r.waitTask(ctx, task.TaskID); err != nil {
		if _, e := r.client.GetVM(ctx, id); !machina.IsNotFound(e) {
			resp.Diagnostics.AddError("The delete did not finish", err.Error())
		}
	}
}

func (r *vmResource) ImportState(ctx context.Context, req resource.ImportStateRequest, resp *resource.ImportStateResponse) {
	resource.ImportStatePassthroughID(ctx, path.Root("id"), req, resp)
}

// fill sets what is not yet known from the controller's answer. Values already there, planned or recorded, stay.
func fill(m *vmModel, vm *machina.VM) {
	unset := func(v attr.Value) bool { return v.IsNull() || v.IsUnknown() }
	m.ID = types.StringValue(vm.ID)
	m.Name = types.StringValue(vm.Name)
	if unset(m.VCPUs) {
		m.VCPUs = types.Int64Value(int64(vm.VCPUs))
	}
	if unset(m.DesiredState) {
		m.DesiredState = types.StringValue(vm.DesiredState)
	}
	if unset(m.HostID) {
		m.HostID = types.StringPointerValue(vm.HostID) // null until scheduled
	}
	if unset(m.Project) {
		m.Project = types.StringPointerValue(vm.Project)
	}
	if unset(m.Memory) {
		m.Memory = types.StringValue(fmt.Sprintf("%dMi", vm.MemoryMiB))
	}
	for _, v := range []*types.String{&m.DiskSize, &m.StorageClass, &m.Network} {
		if v.IsUnknown() {
			*v = types.StringNull()
		}
	}
	m.ObservedState = types.StringValue(vm.ObservedState)
	ip := ""
	if vm.GuestIP != nil {
		ip = *vm.GuestIP
	}
	m.GuestIP = types.StringValue(ip)
}
