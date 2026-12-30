// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// These tests drive the provider over the plugin protocol, the way Terraform does, against a fake controller.
// They need neither a terraform binary nor a Machina host.
package provider

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"

	"github.com/hashicorp/terraform-plugin-framework/providerserver"
	"github.com/hashicorp/terraform-plugin-go/tfprotov6"
	"github.com/hashicorp/terraform-plugin-go/tftypes"
)

// ── fake controller ─────────────────────────────────────────────────────────

type fake struct {
	mu     sync.Mutex
	vms    map[string]map[string]any
	calls  []string
	posted map[string]any
	noHost bool
	srv    *httptest.Server
}

func newFake(t *testing.T) *fake {
	f := &fake{vms: map[string]map[string]any{}}
	f.srv = httptest.NewServer(http.HandlerFunc(f.serve))
	t.Cleanup(f.srv.Close)
	return f
}

func (f *fake) serve(w http.ResponseWriter, r *http.Request) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.calls = append(f.calls, r.Method+" "+r.URL.RequestURI())
	if r.Header.Get("Authorization") != "Bearer tok" {
		w.WriteHeader(http.StatusUnauthorized)
		_, _ = w.Write([]byte(`{"error":"bad key"}`))
		return
	}
	reply := func(v any) { _ = json.NewEncoder(w).Encode(v) }
	task := map[string]any{"task_id": "t1", "id": "t1", "status": "succeeded", "operation": "vm"}
	parts := strings.Split(strings.TrimPrefix(r.URL.Path, "/api/v1/"), "/")
	switch {
	case parts[0] == "tasks":
		reply(task)
	case parts[0] == "hosts":
		reply([]map[string]any{{"id": "h1", "hostname": "node-1", "address": "10.0.0.1", "state": "online", "vm_count": 3}})
	case r.Method == "POST" && len(parts) == 1:
		_ = json.NewDecoder(r.Body).Decode(&f.posted)
		spec := f.posted["spec"].(map[string]any)
		name := f.posted["metadata"].(map[string]any)["name"].(string)
		want := f.posted["desired_state"].(string)
		observed := "running"
		if want == "stopped" {
			observed = "shutoff"
		}
		vm := map[string]any{"id": "vm-1", "name": name, "host_id": "h1", "desired_state": want,
			"observed_state": observed, "vcpus": spec["cpu"].(map[string]any)["cores"], "memory_mib": 2048}
		if p, ok := f.posted["metadata"].(map[string]any)["project"]; ok {
			vm["project"] = p
		}
		if f.noHost {
			vm["host_id"] = nil
		}
		f.vms["vm-1"] = vm
		reply(task)
	case r.Method == "GET" && len(parts) == 1:
		list := []map[string]any{}
		for _, v := range f.vms {
			list = append(list, v)
		}
		reply(list)
	default:
		vm, ok := f.vms[parts[1]]
		if !ok {
			w.WriteHeader(http.StatusNotFound)
			_, _ = w.Write([]byte(`{"error":"vm not found"}`))
			return
		}
		if r.Method == "PATCH" {
			var body map[string]any
			_ = json.NewDecoder(r.Body).Decode(&body)
			vm["tags"] = body["tags"]
			reply(vm)
			return
		}
		if len(parts) == 2 {
			reply(vm)
			return
		}
		switch parts[2] {
		case "delete":
			delete(f.vms, parts[1])
		case "shutdown":
			vm["desired_state"], vm["observed_state"] = "stopped", "shutoff"
		case "start":
			vm["desired_state"], vm["observed_state"] = "running", "running"
		}
		reply(task)
	}
}

func (f *fake) called(prefix string) bool {
	f.mu.Lock()
	defer f.mu.Unlock()
	for _, c := range f.calls {
		if strings.HasPrefix(c, prefix) {
			return true
		}
	}
	return false
}

// ── protocol helpers ────────────────────────────────────────────────────────

type vals = map[string]any

type harness struct {
	t      *testing.T
	server tfprotov6.ProviderServer
	schema *tfprotov6.GetProviderSchemaResponse
	// private is the resource's private state, carried between calls as Terraform does.
	private []byte
}

func newHarness(t *testing.T) *harness {
	t.Helper()
	s, err := providerserver.NewProtocol6WithError(New("test")())()
	if err != nil {
		t.Fatal(err)
	}
	sc, err := s.GetProviderSchema(context.Background(), &tfprotov6.GetProviderSchemaRequest{})
	if err != nil {
		t.Fatal(err)
	}
	return &harness{t: t, server: s, schema: sc}
}

// object builds a value of the schema's type; attributes not named are null.
func (h *harness) object(s *tfprotov6.Schema, set vals) tftypes.Value {
	typ := s.ValueType().(tftypes.Object)
	out := map[string]tftypes.Value{}
	for name, at := range typ.AttributeTypes {
		v, ok := set[name]
		if !ok {
			out[name] = tftypes.NewValue(at, nil)
			continue
		}
		if list, isList := v.([]string); isList {
			items := []tftypes.Value{}
			for _, s := range list {
				items = append(items, tftypes.NewValue(tftypes.String, s))
			}
			v = items
		}
		out[name] = tftypes.NewValue(at, v)
	}
	return tftypes.NewValue(typ, out)
}

func (h *harness) dynamic(v tftypes.Value) *tfprotov6.DynamicValue {
	d, err := tfprotov6.NewDynamicValue(v.Type(), v)
	if err != nil {
		h.t.Fatal(err)
	}
	return &d
}

func (h *harness) decode(s *tfprotov6.Schema, d *tfprotov6.DynamicValue) map[string]tftypes.Value {
	v, err := d.Unmarshal(s.ValueType())
	if err != nil {
		h.t.Fatal(err)
	}
	out := map[string]tftypes.Value{}
	if v.IsNull() {
		return nil
	}
	if err := v.As(&out); err != nil {
		h.t.Fatal(err)
	}
	return out
}

func str(v tftypes.Value) string {
	var s string
	_ = v.As(&s)
	return s
}

func errorText(d []*tfprotov6.Diagnostic) string {
	var out []string
	for _, x := range d {
		if x.Severity == tfprotov6.DiagnosticSeverityError {
			out = append(out, x.Summary+": "+x.Detail)
		}
	}
	return strings.Join(out, "; ")
}

func (h *harness) configure(set vals) string {
	r, err := h.server.ConfigureProvider(context.Background(), &tfprotov6.ConfigureProviderRequest{
		Config: h.dynamic(h.object(h.schema.Provider, set)),
	})
	if err != nil {
		h.t.Fatal(err)
	}
	return errorText(r.Diagnostics)
}

func configured(t *testing.T) (*harness, *fake) {
	t.Helper()
	t.Setenv("MACHINA_URL", "")
	t.Setenv("MACHINA_TOKEN", "")
	f := newFake(t)
	h := newHarness(t)
	if e := h.configure(vals{"url": f.srv.URL, "token": "tok"}); e != "" {
		t.Fatal(e)
	}
	return h, f
}

func (h *harness) vmSchema() *tfprotov6.Schema { return h.schema.ResourceSchemas["machina_vm"] }

// proposed mimics Terraform core: a computed attribute left out of the config keeps its prior value.
func (h *harness) proposed(config, prior tftypes.Value) tftypes.Value {
	if prior.IsNull() {
		return config
	}
	c, p := map[string]tftypes.Value{}, map[string]tftypes.Value{}
	_ = config.As(&c)
	_ = prior.As(&p)
	for _, a := range h.vmSchema().Block.Attributes {
		if a.Computed && c[a.Name].IsNull() {
			c[a.Name] = p[a.Name]
		}
	}
	return tftypes.NewValue(config.Type(), c)
}

type planned struct {
	config, prior tftypes.Value
	response      *tfprotov6.PlanResourceChangeResponse
}

func (h *harness) plan(prior tftypes.Value, set vals) planned {
	h.t.Helper()
	config := h.object(h.vmSchema(), set)
	private := h.private
	if prior.IsNull() {
		private = nil
	}
	r, err := h.server.PlanResourceChange(context.Background(), &tfprotov6.PlanResourceChangeRequest{
		TypeName: "machina_vm", PriorState: h.dynamic(prior), Config: h.dynamic(config),
		ProposedNewState: h.dynamic(h.proposed(config, prior)), PriorPrivate: private,
	})
	if err != nil {
		h.t.Fatal(err)
	}
	if e := errorText(r.Diagnostics); e != "" {
		h.t.Fatal(e)
	}
	return planned{config, prior, r}
}

func (p planned) replaces() []string {
	out := []string{}
	for _, a := range p.response.RequiresReplace {
		out = append(out, a.String())
	}
	return out
}

func (h *harness) apply(p planned) (tftypes.Value, string) {
	h.t.Helper()
	r, err := h.server.ApplyResourceChange(context.Background(), &tfprotov6.ApplyResourceChangeRequest{
		TypeName: "machina_vm", PriorState: h.dynamic(p.prior), Config: h.dynamic(p.config),
		PlannedState: p.response.PlannedState, PlannedPrivate: p.response.PlannedPrivate,
	})
	if err != nil {
		h.t.Fatal(err)
	}
	h.private = r.Private
	if r.NewState == nil {
		return tftypes.Value{}, errorText(r.Diagnostics)
	}
	v, err := r.NewState.Unmarshal(h.vmSchema().ValueType())
	if err != nil {
		h.t.Fatal(err)
	}
	return v, errorText(r.Diagnostics)
}

func (h *harness) create(set vals) tftypes.Value {
	h.t.Helper()
	null := tftypes.NewValue(h.vmSchema().ValueType(), nil)
	state, e := h.apply(h.plan(null, set))
	if e != "" {
		h.t.Fatal(e)
	}
	return state
}

func attrs(v tftypes.Value) map[string]tftypes.Value {
	out := map[string]tftypes.Value{}
	_ = v.As(&out)
	return out
}

// ── provider configuration ──────────────────────────────────────────────────

func TestConfigureNeedsURLAndToken(t *testing.T) {
	t.Setenv("MACHINA_URL", "")
	t.Setenv("MACHINA_TOKEN", "")
	e := newHarness(t).configure(vals{})
	for _, want := range []string{"Missing controller URL", "Missing API key"} {
		if !strings.Contains(e, want) {
			t.Errorf("want %q in %q", want, e)
		}
	}
}

func TestConfigureFallsBackToTheEnvironment(t *testing.T) {
	f := newFake(t)
	t.Setenv("MACHINA_URL", f.srv.URL)
	t.Setenv("MACHINA_TOKEN", "tok")
	if e := newHarness(t).configure(vals{}); e != "" {
		t.Fatal(e)
	}
}

// ── data sources ────────────────────────────────────────────────────────────

func (h *harness) data(name string, set vals) map[string]tftypes.Value {
	h.t.Helper()
	s := h.schema.DataSourceSchemas[name]
	r, err := h.server.ReadDataSource(context.Background(), &tfprotov6.ReadDataSourceRequest{
		TypeName: name, Config: h.dynamic(h.object(s, set)),
	})
	if err != nil {
		h.t.Fatal(err)
	}
	if e := errorText(r.Diagnostics); e != "" {
		h.t.Fatal(e)
	}
	return h.decode(s, r.State)
}

func TestHostsDataSource(t *testing.T) {
	h, _ := configured(t)
	var hosts []tftypes.Value
	_ = h.data("machina_hosts", vals{})["hosts"].As(&hosts)
	if len(hosts) != 1 || str(attrs(hosts[0])["hostname"]) != "node-1" {
		t.Fatalf("unexpected hosts: %v", hosts)
	}
}

func TestVMsDataSourceFiltersByProject(t *testing.T) {
	h, f := configured(t)
	h.data("machina_vms", vals{"project": "web"})
	if !f.called("GET /api/v1/vms?project=web") {
		t.Fatalf("project filter not sent: %v", f.calls)
	}
}

// ── machina_vm ──────────────────────────────────────────────────────────────

func TestCreateUsesDefaults(t *testing.T) {
	h, f := configured(t)
	got := attrs(h.create(vals{"name": "web-1"}))
	if str(got["id"]) != "vm-1" || str(got["desired_state"]) != "running" || str(got["memory"]) != "2048Mi" {
		t.Fatalf("unexpected state: %v", got)
	}
	if spec := f.posted["spec"].(map[string]any); spec["memory"] != "2Gi" {
		t.Fatalf("default memory not sent: %v", spec)
	}
}

func TestCreateWhenNoHostIsAssignedYet(t *testing.T) {
	h, f := configured(t)
	f.noHost = true
	state := h.create(vals{"name": "web-1", "desired_state": "stopped"})
	if !state.IsFullyKnown() {
		t.Fatalf("state still has unknown values, which Terraform rejects: %v", state)
	}
}

func TestReadDropsAMachineDeletedElsewhere(t *testing.T) {
	h, f := configured(t)
	state := h.create(vals{"name": "web-1"})
	f.mu.Lock()
	delete(f.vms, "vm-1")
	f.mu.Unlock()
	r, err := h.server.ReadResource(context.Background(), &tfprotov6.ReadResourceRequest{
		TypeName: "machina_vm", CurrentState: h.dynamic(state),
	})
	if err != nil {
		t.Fatal(err)
	}
	if e := errorText(r.Diagnostics); e != "" || h.decode(h.vmSchema(), r.NewState) != nil {
		t.Fatalf("want the resource removed, got error %q", e)
	}
}

func TestDelete(t *testing.T) {
	h, f := configured(t)
	state := h.create(vals{"name": "web-1"})
	null := tftypes.NewValue(h.vmSchema().ValueType(), nil)
	r, err := h.server.ApplyResourceChange(context.Background(), &tfprotov6.ApplyResourceChangeRequest{
		TypeName: "machina_vm", PriorState: h.dynamic(state), PlannedState: h.dynamic(null), Config: h.dynamic(null),
	})
	if err != nil {
		t.Fatal(err)
	}
	if e := errorText(r.Diagnostics); e != "" || !f.called("POST /api/v1/vms/vm-1/delete") {
		t.Fatalf("delete failed: %q %v", e, f.calls)
	}
}

func TestStoppingAMachineKeepsIt(t *testing.T) {
	h, f := configured(t)
	state := h.create(vals{"name": "web-1"})
	p := h.plan(state, vals{"name": "web-1", "desired_state": "stopped"})
	if r := p.replaces(); len(r) > 0 {
		t.Fatalf("stopping a machine would DESTROY and rebuild it, because of: %v", r)
	}
	got, e := h.apply(p)
	if e != "" || str(attrs(got)["observed_state"]) != "shutoff" || !f.called("POST /api/v1/vms/vm-1/shutdown") {
		t.Fatalf("not shut down: %q %v", e, f.calls)
	}
}

func TestEditingTagsKeepsTheMachine(t *testing.T) {
	h, _ := configured(t)
	state := h.create(vals{"name": "web-1"})
	if r := h.plan(state, vals{"name": "web-1", "tags": []string{"prod"}}).replaces(); len(r) > 0 {
		t.Fatalf("adding a tag would DESTROY and rebuild the machine, because of: %v", r)
	}
}

func TestChangingCPUsReplacesTheMachine(t *testing.T) {
	h, _ := configured(t)
	state := h.create(vals{"name": "web-1", "vcpus": 1, "memory": "2Gi", "disk_size": "20Gi",
		"storage_class": "silver", "network": "default", "host_id": "h1", "desired_state": "running"})
	r := h.plan(state, vals{"name": "web-1", "vcpus": 4, "memory": "2Gi", "disk_size": "20Gi",
		"storage_class": "silver", "network": "default", "host_id": "h1", "desired_state": "running"}).replaces()
	if len(r) == 0 {
		t.Fatal("the schema says changing vcpus replaces the machine, but the plan updates it in place (and nothing applies it)")
	}
}

func TestChangingMemoryReplacesTheMachine(t *testing.T) {
	h, _ := configured(t)
	state := h.create(vals{"name": "web-1", "memory": "2Gi"})
	if r := h.plan(state, vals{"name": "web-1", "memory": "8Gi"}).replaces(); len(r) == 0 {
		t.Fatal("changing memory should replace the machine")
	}
}

func TestEditingTagsSendsThem(t *testing.T) {
	h, f := configured(t)
	state := h.create(vals{"name": "web-1", "tags": []string{"old"}})
	for _, tags := range [][]string{{"prod"}, nil} {
		set := vals{"name": "web-1"}
		want := 0
		if tags != nil {
			set["tags"], want = tags, len(tags)
		}
		got, e := h.apply(h.plan(state, set))
		if e != "" {
			t.Fatal(e)
		}
		state = got
		if sent, ok := f.vms["vm-1"]["tags"].([]any); !ok || len(sent) != want {
			t.Fatalf("tags %v not applied, controller has %v", tags, f.vms["vm-1"]["tags"])
		}
	}
}

func (h *harness) imported(t *testing.T) tftypes.Value {
	t.Helper()
	r, err := h.server.ReadResource(context.Background(), &tfprotov6.ReadResourceRequest{
		TypeName: "machina_vm", CurrentState: h.dynamic(h.object(h.vmSchema(), vals{"id": "vm-1"})),
	})
	if err != nil {
		t.Fatal(err)
	}
	if e := errorText(r.Diagnostics); e != "" {
		t.Fatal(e)
	}
	v, err := r.NewState.Unmarshal(h.vmSchema().ValueType())
	if err != nil {
		t.Fatal(err)
	}
	return v
}

func TestImportedMachineIsNotReplaced(t *testing.T) {
	h, _ := configured(t)
	h.create(vals{"name": "web-1", "project": "web"})
	state := h.imported(t)
	for _, set := range []vals{
		{"name": "web-1"},
		{"name": "web-1", "project": "web", "vcpus": 1, "memory": "2Gi", "disk_size": "40Gi",
			"storage_class": "gold", "network": "lan", "host_id": "h1"},
	} {
		if r := h.plan(state, set).replaces(); len(r) > 0 {
			t.Fatalf("importing then planning %v would DESTROY the machine, because of: %v", set, r)
		}
	}
}

func TestChangingARealSettingStillReplaces(t *testing.T) {
	h, _ := configured(t)
	state := h.create(vals{"name": "web-1"})
	for name, value := range map[string]any{"storage_class": "gold", "network": "lan",
		"project": "other", "vcpus": 8, "memory": "4096Mi"} {
		if r := h.plan(state, vals{"name": "web-1", name: value}).replaces(); len(r) == 0 {
			t.Errorf("changing %s should replace the machine", name)
		}
	}
}
