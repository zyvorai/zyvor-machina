// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

package provider

import (
	"context"
	"fmt"
	"net/url"
	"strconv"
	"strings"
	"time"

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
	_ resource.Resource                = &vmResource{}
	_ resource.ResourceWithConfigure   = &vmResource{}
	_ resource.ResourceWithImportState = &vmResource{}
)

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
}

func (r *vmResource) Metadata(_ context.Context, req resource.MetadataRequest, resp *resource.MetadataResponse) {
	resp.TypeName = req.ProviderTypeName + "_vm"
}

func (r *vmResource) Schema(_ context.Context, _ resource.SchemaRequest, resp *resource.SchemaResponse) {
	// An attribute the user left out keeps its prior value, and only a configured change replaces the machine.
	// Without this, any edit (even stopping it) would mark these unknown and destroy the machine and its disks.
	keep := stringplanmodifier.UseStateForUnknown()
	replace := []planmodifier.String{stringplanmodifier.RequiresReplace()}
	placed := []planmodifier.String{keep, stringplanmodifier.RequiresReplaceIfConfigured()}
	sized := []planmodifier.String{keep, replaceIfDifferent(sameSize)}
	named := []planmodifier.String{keep, replaceIfDifferent(sameText)}
	resp.Schema = schema.Schema{
		Description: "A virtual machine. Changing its name, project, size, disk, network or host replaces it; `desired_state` and `tags` are applied in place.",
		Attributes: map[string]schema.Attribute{
			"id":      schema.StringAttribute{Computed: true, PlanModifiers: []planmodifier.String{keep}},
			"name":    schema.StringAttribute{Required: true, PlanModifiers: replace, Description: "Machine name (unique)."},
			"project": schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: placed, Description: "Project to create it in."},
			"vcpus": schema.Int64Attribute{Optional: true, Computed: true, Description: "vCPU cores (default 1). Changing it replaces the machine.",
				PlanModifiers: []planmodifier.Int64{int64planmodifier.UseStateForUnknown(), int64planmodifier.RequiresReplaceIfConfigured()}},
			"memory":         schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: sized, Description: "Memory, e.g. \"4Gi\" (default 2Gi)."},
			"disk_size":      schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: sized, Description: "Root disk size, e.g. \"40Gi\" (default 20Gi)."},
			"storage_class":  schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: named, Description: "Storage class (default silver)."},
			"network":        schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: named, Description: "Network name (default \"default\")."},
			"host_id":        schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: placed, Description: "Pin to a host; omit to let the scheduler place it."},
			"tags":           schema.ListAttribute{Optional: true, ElementType: types.StringType, Description: "Free-form tags."},
			"desired_state":  schema.StringAttribute{Optional: true, Computed: true, PlanModifiers: []planmodifier.String{keep}, Description: "\"running\" (default) or \"stopped\"."},
			"observed_state": schema.StringAttribute{Computed: true, Description: "What the hypervisor reports."},
			"guest_ip":       schema.StringAttribute{Computed: true, Description: "Guest IP once the agent reports it."},
		},
	}
}

// replaceIfDifferent replaces the machine when a configured value differs from the recorded one. An imported machine
// has no recorded disk, storage class or network (the controller does not report them), so the first configured
// value is taken on trust rather than destroying the machine to enforce it.
func replaceIfDifferent(same func(a, b string) bool) planmodifier.String {
	const desc = "Changing this value replaces the machine."
	return stringplanmodifier.RequiresReplaceIf(func(_ context.Context, req planmodifier.StringRequest, resp *stringplanmodifier.RequiresReplaceIfFuncResponse) {
		if req.ConfigValue.IsNull() {
			return
		}
		if req.StateValue.IsNull() {
			resp.Diagnostics.AddAttributeWarning(req.Path, "Value not verified",
				"The controller does not report this for an existing machine, so it is recorded as written and nothing is changed.")
			return
		}
		resp.RequiresReplace = req.ConfigValue.IsUnknown() || !same(req.StateValue.ValueString(), req.ConfigValue.ValueString())
	}, desc, desc)
}

func sameText(a, b string) bool { return a == b }

// sameSize treats "2Gi" and "2048Mi" as equal.
func sameSize(a, b string) bool {
	x, okx := bytesOf(a)
	y, oky := bytesOf(b)
	if okx && oky {
		return x == y
	}
	return a == b
}

func bytesOf(s string) (int64, bool) {
	for i, unit := range []string{"Ki", "Mi", "Gi", "Ti"} {
		if n, ok := strings.CutSuffix(s, unit); ok {
			v, err := strconv.ParseInt(n, 10, 64)
			return v << (10 * (i + 1)), err == nil
		}
	}
	return 0, false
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

func (r *vmResource) Create(ctx context.Context, req resource.CreateRequest, resp *resource.CreateResponse) {
	var plan vmModel
	resp.Diagnostics.Append(req.Plan.Get(ctx, &plan)...)
	if resp.Diagnostics.HasError() {
		return
	}
	var tags []string
	if !plan.Tags.IsNull() {
		resp.Diagnostics.Append(plan.Tags.ElementsAs(ctx, &tags, false)...)
	}
	task, err := r.client.CreateVM(ctx, machina.CreateVMRequest{
		Name: plan.Name.ValueString(), Project: plan.Project.ValueString(), VCPUs: int(plan.VCPUs.ValueInt64()),
		Memory: plan.Memory.ValueString(), DiskSize: plan.DiskSize.ValueString(), StorageClass: plan.StorageClass.ValueString(),
		Network: plan.Network.ValueString(), HostID: plan.HostID.ValueString(), Tags: tags, DesiredState: plan.DesiredState.ValueString(),
	})
	if err != nil {
		resp.Diagnostics.AddError("Creating the machine failed", err.Error())
		return
	}
	if _, err := r.client.WaitTask(ctx, task.TaskID, 2*time.Second); err != nil {
		resp.Diagnostics.AddError("The machine did not finish building", err.Error())
		return
	}
	vm, err := r.client.FindVMByName(ctx, plan.Name.ValueString())
	if err != nil || vm == nil {
		resp.Diagnostics.AddError("The machine was created but could not be found", fmt.Sprint(err))
		return
	}
	if plan.DesiredState.ValueString() != "stopped" && vm.ObservedState != "running" {
		if v, err := r.client.WaitVMState(ctx, vm.ID, "running", 3*time.Second); err == nil {
			vm = v
		} else {
			resp.Diagnostics.AddWarning("Machine is not running yet", err.Error())
		}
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
	fill(&plan, vm)
	resp.Diagnostics.Append(resp.State.Set(ctx, plan)...)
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
	fill(&state, vm)
	resp.Diagnostics.Append(resp.State.Set(ctx, state)...)
}

// Update applies power state and tags; everything else that changes replaces the machine.
func (r *vmResource) Update(ctx context.Context, req resource.UpdateRequest, resp *resource.UpdateResponse) {
	var plan, state vmModel
	resp.Diagnostics.Append(req.Plan.Get(ctx, &plan)...)
	resp.Diagnostics.Append(req.State.Get(ctx, &state)...)
	if resp.Diagnostics.HasError() {
		return
	}
	id := state.ID.ValueString()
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
	}
	want := plan.DesiredState.ValueString()
	if want != "" && want != state.DesiredState.ValueString() {
		action, target := "start", "running"
		if want == "stopped" {
			action, target = "shutdown", "shutoff"
		}
		task, err := r.client.Power(ctx, id, action)
		if err != nil {
			resp.Diagnostics.AddError("Changing the power state failed", err.Error())
			return
		}
		if _, err := r.client.WaitTask(ctx, task.TaskID, 2*time.Second); err != nil {
			resp.Diagnostics.AddError("The power change did not finish", err.Error())
			return
		}
		_, _ = r.client.WaitVMState(ctx, id, target, 3*time.Second)
	}
	vm, err := r.client.GetVM(ctx, id)
	if err != nil {
		resp.Diagnostics.AddError("Reading the machine failed", err.Error())
		return
	}
	plan.ID = state.ID
	fill(&plan, vm)
	resp.Diagnostics.Append(resp.State.Set(ctx, plan)...)
}

func (r *vmResource) Delete(ctx context.Context, req resource.DeleteRequest, resp *resource.DeleteResponse) {
	var state vmModel
	resp.Diagnostics.Append(req.State.Get(ctx, &state)...)
	if resp.Diagnostics.HasError() {
		return
	}
	task, err := r.client.DeleteVM(ctx, state.ID.ValueString())
	if machina.IsNotFound(err) {
		return
	}
	if err != nil {
		resp.Diagnostics.AddError("Deleting the machine failed", err.Error())
		return
	}
	if _, err := r.client.WaitTask(ctx, task.TaskID, 2*time.Second); err != nil {
		resp.Diagnostics.AddError("The delete did not finish", err.Error())
	}
}

func (r *vmResource) ImportState(ctx context.Context, req resource.ImportStateRequest, resp *resource.ImportStateResponse) {
	resource.ImportStatePassthroughID(ctx, path.Root("id"), req, resp)
}

// fill copies what the controller reports into the model, keeping the user's own spelling for sizes.
func fill(m *vmModel, vm *machina.VM) {
	m.ID = types.StringValue(vm.ID)
	m.Name = types.StringValue(vm.Name)
	m.VCPUs = types.Int64Value(int64(vm.VCPUs))
	m.DesiredState = types.StringValue(vm.DesiredState)
	m.ObservedState = types.StringValue(vm.ObservedState)
	if vm.HostID != nil {
		m.HostID = types.StringValue(*vm.HostID)
	} else if m.HostID.IsUnknown() {
		m.HostID = types.StringNull() // not scheduled yet
	}
	if m.Project.IsNull() || m.Project.IsUnknown() {
		m.Project = types.StringPointerValue(vm.Project)
	}
	if vm.GuestIP != nil {
		m.GuestIP = types.StringValue(*vm.GuestIP)
	} else {
		m.GuestIP = types.StringValue("")
	}
	if m.Memory.IsNull() || m.Memory.IsUnknown() {
		m.Memory = types.StringValue(fmt.Sprintf("%dMi", vm.MemoryMiB))
	}
	if m.DiskSize.IsUnknown() {
		m.DiskSize = types.StringNull()
	}
	if m.StorageClass.IsUnknown() {
		m.StorageClass = types.StringNull()
	}
	if m.Network.IsUnknown() {
		m.Network = types.StringNull()
	}
}
