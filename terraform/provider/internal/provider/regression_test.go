// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Regression tests for the ways the provider could lose data, orphan a machine or wait for ever. The fake here
// follows the controller's behaviour (controller/src/api/vms/mod.rs, controller/src/tasks/worker.rs): libvirt names
// are unique, sizes are parsed as parse_memory_mib/parse_size_gib do, a disk file is named after the machine and
// survives a delete without delete_disks.
package provider

import (
	"cmp"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"maps"
	"math"
	"net/http"
	"net/http/httptest"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/hashicorp/terraform-plugin-go/tfprotov6"
	"github.com/hashicorp/terraform-plugin-go/tftypes"
)

type ctl struct {
	mu    sync.Mutex
	vms   map[string]map[string]any
	tasks map[string]map[string]any
	disks map[string]string // name -> size the disk was created with
	calls []string
	n     int
	srv   *httptest.Server

	failTask       string // operation whose task fails
	failRoute      string // "METHOD /path-suffix" answered with 500
	ignoreShutdown bool   // a guest that does not answer ACPI
	stuck          bool   // new tasks never finish
	failList       bool   // listing fails once a machine has been requested

	cloudInit    map[string]string // spec.cloud_init of the last create
	unregistered bool              // the host has a pool the controller has not discovered
	noPools      bool
	poolState    string // "" means running
	offline      bool
}

func memMiB(s string) (int64, bool) {
	for suf, mul := range map[string]float64{"Gi": 1024, "G": 1024} {
		if n, ok := strings.CutSuffix(s, suf); ok {
			f, err := strconv.ParseFloat(n, 64)
			return int64(math.Round(f * mul)), err == nil && f > 0
		}
	}
	n, err := strconv.ParseInt(strings.TrimSuffix(s, "Mi"), 10, 64)
	return n, err == nil && n > 0
}

func (c *ctl) serve(w http.ResponseWriter, r *http.Request) {
	c.mu.Lock()
	defer c.mu.Unlock()
	raw, _ := io.ReadAll(r.Body)
	r.Body = io.NopCloser(strings.NewReader(string(raw)))
	c.calls = append(c.calls, strings.TrimSpace(r.Method+" "+r.URL.RequestURI()+" "+string(raw)))
	reply := func(code int, v any) { w.WriteHeader(code); _ = json.NewEncoder(w).Encode(v) }
	fail := func(code int, msg string) { reply(code, map[string]any{"error": msg}) }
	if c.failRoute != "" {
		m, suf, _ := strings.Cut(c.failRoute, " ")
		if r.Method == m && strings.HasSuffix(r.URL.Path, suf) {
			fail(500, "injected")
			return
		}
	}
	task := func(op string) {
		c.n++
		id := fmt.Sprintf("task-%d", c.n)
		t := map[string]any{"id": id, "operation": op, "status": "succeeded"}
		if c.failTask == op {
			t["status"], t["message"] = "failed", "agent said no"
		}
		if c.stuck {
			t["status"] = "running"
		}
		c.tasks[id] = t
		reply(200, map[string]any{"task_id": id, "status": "pending", "operation": op})
	}
	p := strings.Split(strings.TrimPrefix(r.URL.Path, "/api/v1/"), "/")
	switch {
	case p[0] == "templates":
		reply(200, []map[string]any{
			{"id": "i1", "name": "ubuntu-24.04", "version": "1.0.0", "os_family": "linux", "category": "Linux", "cloud_init": true},
			{"id": "i2", "name": "debian-13", "version": "1.0.0", "os_family": nil, "category": "Linux", "cloud_init": true},
		})
	case p[0] == "hosts":
		state := "online"
		if c.offline {
			state = "offline"
		}
		reply(200, []map[string]any{{"id": "h1", "hostname": "node-1", "state": state}})
	case r.URL.Path == "/api/v1/storage/pools":
		reply(200, []map[string]any{{"id": "p1", "name": "default"}})
	case r.URL.Path == "/api/v1/storage/pools/live":
		pools := []map[string]any{{"name": "default", "state": cmp.Or(c.poolState, "running")}}
		if c.noPools {
			pools = pools[:0]
		}
		if c.unregistered {
			pools = append(pools, map[string]any{"name": "other", "state": "running"})
		}
		reply(200, map[string]any{"host_id": r.URL.Query().Get("host_id"), "pools": pools})
	case r.URL.Path == "/api/v1/storage/pools/p1/volumes":
		vols := []map[string]any{}
		for name := range c.disks {
			vols = append(vols, map[string]any{"name": name + ".qcow2", "path": "/var/lib/libvirt/images/" + name + ".qcow2"})
		}
		reply(200, map[string]any{"pool": "default", "volumes": vols})
	case p[0] == "tasks":
		if t, ok := c.tasks[p[1]]; ok {
			reply(200, t)
		} else {
			fail(404, "not found")
		}
	case p[0] != "vms":
		fail(404, "not found")
	case r.Method == "POST" && len(p) == 1:
		var b struct {
			Metadata struct{ Name, Project string }
			Spec     struct {
				CPU       struct{ Cores int }
				Memory    string
				Storage   []struct{ Size string }
				Template  string            `json:"template_ref"`
				CloudInit map[string]string `json:"cloud_init"`
			}
			Tags    []string
			Desired string `json:"desired_state"`
			HostID  string `json:"host_id"`
		}
		_ = json.NewDecoder(r.Body).Decode(&b)
		mem, ok := memMiB(b.Spec.Memory)
		if !ok {
			fail(400, "bad memory")
			return
		}
		for _, v := range c.vms {
			if v["name"] == b.Metadata.Name && v["inventory_source"] == "libvirt" {
				fail(409, "A resource with this name already exists")
				return
			}
		}
		c.n++
		id := fmt.Sprintf("vm-%d", c.n)
		if b.HostID == "" {
			b.HostID = "h1"
		}
		if b.Metadata.Project == "" {
			b.Metadata.Project = "default"
		}
		obs := "running"
		if c.failTask == "vm.apply" {
			obs = "unknown"
		} else if b.Desired != "running" {
			obs = "shutoff"
		}
		c.vms[id] = map[string]any{"id": id, "name": b.Metadata.Name, "host_id": b.HostID, "desired_state": b.Desired,
			"observed_state": obs, "vcpus": b.Spec.CPU.Cores, "memory_mib": mem, "project": b.Metadata.Project, "tags": b.Tags, "inventory_source": "libvirt"}
		c.cloudInit = b.Spec.CloudInit
		// agent/src/libvirt_ops.rs apply_vm: an existing file is reused, unless a template is given and no domain of
		// this name is defined, when it is deleted and built again.
		if b.Spec.Template != "" {
			c.disks[b.Metadata.Name] = b.Spec.Storage[0].Size + " from " + b.Spec.Template
		} else if _, kept := c.disks[b.Metadata.Name]; !kept {
			c.disks[b.Metadata.Name] = b.Spec.Storage[0].Size
		}
		task("vm.apply")
	case r.Method == "GET" && len(p) == 1:
		if c.failList && c.requested() {
			fail(500, "injected")
			return
		}
		list := []map[string]any{}
		for _, id := range slices.Sorted(maps.Keys(c.vms)) {
			list = append(list, c.vms[id])
		}
		reply(200, list)
	default:
		vm, ok := c.vms[p[1]]
		if !ok {
			fail(404, "not found")
			return
		}
		switch {
		case r.Method == "PATCH":
			var b map[string]any
			_ = json.NewDecoder(r.Body).Decode(&b)
			vm["tags"] = b["tags"]
			reply(200, vm)
		case r.Method == "GET":
			reply(200, vm)
		case p[2] == "disks":
			var b struct {
				Size int `json:"size_gb"`
			}
			_ = json.NewDecoder(r.Body).Decode(&b)
			if vm["observed_state"] != "running" {
				c.failTask = "vm.disk.resize"
			}
			if c.failTask != "vm.disk.resize" {
				c.disks[vm["name"].(string)] = fmt.Sprintf("%dGi", b.Size)
			}
			task("vm.disk.resize")
		case p[2] == "delete":
			if vm["observed_state"] == "missing" { // delete_vm: row dropped, "completed", task_id is the VM id
				delete(c.vms, p[1])
				reply(200, map[string]any{"task_id": p[1], "status": "completed", "operation": "vm.delete"})
				return
			}
			var b struct {
				DeleteDisks bool `json:"delete_disks"`
			}
			_ = json.NewDecoder(r.Body).Decode(&b)
			if c.failTask != "vm.delete" && !c.stuck {
				if b.DeleteDisks {
					delete(c.disks, vm["name"].(string))
				}
				delete(c.vms, p[1])
			}
			task("vm.delete")
		case p[2] == "start":
			vm["desired_state"] = "running"
			if c.failTask != "vm.power" {
				vm["observed_state"] = "running"
			}
			task("vm.power")
		case p[2] == "shutdown":
			vm["desired_state"] = "stopped"
			if c.failTask != "vm.power" && !c.ignoreShutdown {
				vm["observed_state"] = "shutoff"
			}
			task("vm.power")
		}
	}
}

func (c *ctl) requested() bool {
	return slices.ContainsFunc(c.calls, func(s string) bool { return strings.HasPrefix(s, "POST /api/v1/vms {") })
}

// sent returns the requests that start with prefix.
func (c *ctl) sent(prefix string) (out []string) {
	c.mu.Lock()
	defer c.mu.Unlock()
	for _, s := range c.calls {
		if strings.HasPrefix(s, prefix) {
			out = append(out, s)
		}
	}
	return out
}

func (c *ctl) set(state tftypes.Value, key string, v any) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.vms[str(attrs(state)["id"])][key] = v
}

func adv(t *testing.T) (*harness, *ctl) {
	t.Helper()
	t.Setenv("MACHINA_URL", "")
	t.Setenv("MACHINA_TOKEN", "")
	task, power, tp, sp := taskTimeout, powerTimeout, taskPoll, statePoll
	taskTimeout, powerTimeout, taskPoll, statePoll = time.Second, 50*time.Millisecond, time.Millisecond, time.Millisecond
	t.Cleanup(func() { taskTimeout, powerTimeout, taskPoll, statePoll = task, power, tp, sp })
	c := &ctl{vms: map[string]map[string]any{}, tasks: map[string]map[string]any{}, disks: map[string]string{}}
	c.srv = httptest.NewServer(http.HandlerFunc(c.serve))
	t.Cleanup(c.srv.Close)
	h := newHarness(t)
	if e := h.configure(vals{"url": c.srv.URL, "token": "tok"}); e != "" {
		t.Fatal(e)
	}
	return h, c
}

func (h *harness) null() tftypes.Value { return tftypes.NewValue(h.vmSchema().ValueType(), nil) }

// refresh runs a Read; a null value means the resource was dropped from state.
func (h *harness) refresh(state tftypes.Value) (tftypes.Value, string) {
	h.t.Helper()
	r, err := h.server.ReadResource(context.Background(), &tfprotov6.ReadResourceRequest{
		TypeName: "machina_vm", CurrentState: h.dynamic(state), Private: h.private,
	})
	if err != nil {
		h.t.Fatal(err)
	}
	h.private = r.Private
	v, err := r.NewState.Unmarshal(h.vmSchema().ValueType())
	if err != nil {
		h.t.Fatal(err)
	}
	return v, errorText(r.Diagnostics)
}

func allText(d []*tfprotov6.Diagnostic) string {
	var out []string
	for _, x := range d {
		out = append(out, x.Summary+": "+x.Detail)
	}
	return strings.Join(out, "; ")
}

// check plans like plan, but returns the diagnostics for the caller to inspect.
func (h *harness) check(prior tftypes.Value, set vals) (planned, string) {
	h.t.Helper()
	config := h.object(h.vmSchema(), set)
	r, err := h.server.PlanResourceChange(context.Background(), &tfprotov6.PlanResourceChangeRequest{
		TypeName: "machina_vm", PriorState: h.dynamic(prior), Config: h.dynamic(config),
		ProposedNewState: h.dynamic(h.proposed(config, prior)), PriorPrivate: h.private,
	})
	if err != nil {
		h.t.Fatal(err)
	}
	return planned{config, prior, r}, allText(r.Diagnostics)
}

func (h *harness) noChange(p planned) bool {
	v, err := p.response.PlannedState.Unmarshal(h.vmSchema().ValueType())
	if err != nil {
		h.t.Fatal(err)
	}
	return v.Equal(p.prior) && len(p.replaces()) == 0
}

func (h *harness) mustApply(p planned) tftypes.Value {
	h.t.Helper()
	state, e := h.apply(p)
	if e != "" {
		h.t.Fatal(e)
	}
	return state
}

func (h *harness) destroy(state tftypes.Value) string {
	h.t.Helper()
	r, err := h.server.ApplyResourceChange(context.Background(), &tfprotov6.ApplyResourceChangeRequest{
		TypeName: "machina_vm", PriorState: h.dynamic(state), PlannedState: h.dynamic(h.null()), Config: h.dynamic(h.null()),
	})
	if err != nil {
		h.t.Fatal(err)
	}
	return errorText(r.Diagnostics)
}

// ── sizes and drift never replace a machine ─────────────────────────────────

func TestEquivalentSizeSpellingsAreNoChange(t *testing.T) {
	for _, c := range []struct{ attr, from, to string }{
		{"memory", "2Gi", "2048Mi"}, {"memory", "2Gi", "2G"}, {"memory", "2Gi", "2048"}, {"memory", "1.5Gi", "1536Mi"},
		{"disk_size", "20Gi", "20G"}, {"disk_size", "20Gi", "20"}, {"disk_size", "1024Gi", "1Ti"},
	} {
		h, _ := adv(t)
		state := h.create(vals{"name": "a", c.attr: c.from})
		if p := h.plan(state, vals{"name": "a", c.attr: c.to}); !h.noChange(p) {
			t.Errorf("respelling %s %q as %q is a change (replaces %v)", c.attr, c.from, c.to, p.replaces())
		}
	}
}

func TestSizesAreSentInOneForm(t *testing.T) {
	h, c := adv(t)
	h.create(vals{"name": "a", "memory": "1.5G", "disk_size": "1Ti"})
	body := c.sent("POST /api/v1/vms {")[0]
	if !strings.Contains(body, `"memory":"1536Mi"`) || !strings.Contains(body, `"size":"1024Gi"`) {
		t.Fatal(body)
	}
}

func TestMachineMovedToAnotherHostIsLeftAlone(t *testing.T) {
	h, c := adv(t)
	cfg := vals{"name": "a", "host_id": "h1"}
	state := h.create(cfg)
	c.set(state, "host_id", "h2")
	state, _ = h.refresh(state)
	p, d := h.check(state, cfg)
	if !h.noChange(p) || !strings.Contains(d, "another host") {
		t.Fatalf("replaces %v, diagnostics %q", p.replaces(), d)
	}
	// Other edits still apply in place.
	got := h.mustApply(h.plan(state, vals{"name": "a", "host_id": "h1", "tags": []string{"x"}}))
	if str(attrs(got)["host_id"]) != "h2" {
		t.Fatal(got)
	}
	// A replacement would build on h1 while the disk stays on h2.
	if _, d := h.check(got, vals{"name": "a", "host_id": "h1", "vcpus": 4, "tags": []string{"x"}}); !strings.Contains(d, "leave the disk behind") {
		t.Fatal(d)
	}
}

func TestVCPUsAndMemoryChangedOutsideDoNotReplace(t *testing.T) {
	h, c := adv(t)
	cfg := vals{"name": "a", "vcpus": 2, "memory": "2Gi"}
	state := h.create(cfg)
	c.set(state, "vcpus", 4)
	c.set(state, "memory_mib", 8192)
	for range 2 { // the difference stays visible and harmless on later runs
		state, _ = h.refresh(state)
		p, d := h.check(state, cfg)
		if !h.noChange(p) || !strings.Contains(d, "Changed outside Terraform") {
			t.Fatalf("replaces %v, diagnostics %q", p.replaces(), d)
		}
	}
	if str(attrs(state)["memory"]) != "8192Mi" {
		t.Fatalf("drift not reported: %v", state)
	}
	// Matching the configuration to the machine is quiet; changing it to something else replaces.
	if p, d := h.check(state, vals{"name": "a", "vcpus": 4, "memory": "8Gi"}); !h.noChange(p) || d != "" {
		t.Fatalf("replaces %v, diagnostics %q", p.replaces(), d)
	}
	for _, set := range []vals{{"name": "a", "vcpus": 8, "memory": "8Gi"}, {"name": "a", "vcpus": 4, "memory": "16Gi"}} {
		if p := h.plan(state, set); len(p.replaces()) == 0 {
			t.Errorf("%v should replace", set)
		}
	}
}

func TestStateFromAnOlderProviderStillTellsDriftApart(t *testing.T) {
	h, c := adv(t)
	cfg := vals{"name": "a", "vcpus": 2, "memory": "2Gi"}
	state := h.create(cfg)
	h.private = nil
	c.set(state, "vcpus", 4)
	state, _ = h.refresh(state)
	if p := h.plan(state, cfg); !h.noChange(p) {
		t.Fatal(p.replaces())
	}
}

func TestTagDriftIsSeenAndPutBack(t *testing.T) {
	h, c := adv(t)
	cfg := vals{"name": "a", "tags": []string{"prod"}}
	state := h.create(cfg)
	c.set(state, "tags", []string{"else"})
	drifted, _ := h.refresh(state)
	if drifted.Equal(state) {
		t.Fatal("no drift reported")
	}
	if got := h.mustApply(h.plan(drifted, cfg)); !attrs(got)["tags"].Equal(attrs(state)["tags"]) {
		t.Fatal(got)
	}
}

func TestUnmanagedTagsAreLeftAlone(t *testing.T) {
	h, c := adv(t)
	cfg := vals{"name": "a"}
	state := h.create(cfg)
	c.set(state, "tags", []string{"set-in-the-ui"})
	state, _ = h.refresh(state)
	if !h.noChange(h.plan(state, cfg)) || !attrs(state)["tags"].IsNull() {
		t.Fatal(state)
	}
}

// ── disks ───────────────────────────────────────────────────────────────────

func TestDiskGrowsInPlace(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a", "disk_size": "20Gi"})
	p := h.plan(state, vals{"name": "a", "disk_size": "40Gi"})
	if r := p.replaces(); len(r) > 0 {
		t.Fatal(r)
	}
	got := h.mustApply(p)
	calls := c.sent("POST /api/v1/vms/" + str(attrs(state)["id"]) + "/disks/resize/vda")
	if len(calls) != 1 || !strings.HasSuffix(calls[0], `{"size_gb":40}`) || str(attrs(got)["disk_size"]) != "40Gi" || c.disks["a"] != "40Gi" {
		t.Fatal(calls, got)
	}
}

func TestDiskChangesThatWouldNotHappenFailThePlan(t *testing.T) {
	h, _ := adv(t)
	state := h.create(vals{"name": "a", "disk_size": "20Gi"})
	stopped := h.mustApply(h.plan(state, vals{"name": "a", "disk_size": "20Gi", "desired_state": "stopped"}))
	for want, c := range map[string]struct {
		prior tftypes.Value
		set   vals
	}{
		"cannot shrink":           {state, vals{"name": "a", "disk_size": "10Gi"}},
		"in a replacement":        {state, vals{"name": "a", "disk_size": "40Gi", "vcpus": 8}},
		"stopped machine cannot":  {stopped, vals{"name": "a", "disk_size": "40Gi", "desired_state": "stopped"}},
		"machine cannot grow":     {stopped, vals{"name": "a", "disk_size": "40Gi"}},
		"cannot change in a repl": {state, vals{"name": "a", "disk_size": "40Gi", "network": "lan"}},
	} {
		if _, d := h.check(c.prior, c.set); !strings.Contains(d, want) {
			t.Errorf("%v: want %q, got %q", c.set, want, d)
		}
	}
	// A new name is a new disk, so any size is fine there.
	if _, d := h.check(state, vals{"name": "b", "disk_size": "10Gi"}); d != "" {
		t.Error(d)
	}
}

func TestStartingAndGrowingTogether(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a", "desired_state": "stopped"})
	got := h.mustApply(h.plan(state, vals{"name": "a", "desired_state": "running", "disk_size": "40Gi"}))
	if c.disks["a"] != "40Gi" || str(attrs(got)["observed_state"]) != "running" {
		t.Fatal(got, c.disks)
	}
}

func TestFailedResizeKeepsTheOldSize(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a", "disk_size": "20Gi"})
	c.failTask = "vm.disk.resize"
	got, e := h.apply(h.plan(state, vals{"name": "a", "disk_size": "40Gi"}))
	if e == "" || str(attrs(got)["disk_size"]) != "20Gi" {
		t.Fatal(e, got)
	}
}

func TestDestroyNeverAsksForDisksToBeDeleted(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a"})
	if e := h.destroy(state); e != "" {
		t.Fatal(e)
	}
	if calls := c.sent("POST /api/v1/vms/" + str(attrs(state)["id"]) + "/delete"); len(calls) != 1 || strings.Contains(calls[0], "delete_disks") {
		t.Fatal(calls)
	}
	if _, kept := c.disks["a"]; !kept {
		t.Fatal("disk deleted")
	}
}

// ── failures ────────────────────────────────────────────────────────────────

func TestFailedCreateIsRecorded(t *testing.T) {
	for name, set := range map[string]func(*ctl){
		"apply task fails": func(c *ctl) { c.failTask = "vm.apply" },
		"task poll fails":  func(c *ctl) { c.failRoute = "GET /task-2" },
	} {
		h, c := adv(t)
		set(c)
		state, e := h.apply(h.plan(h.null(), vals{"name": "a"}))
		if e == "" || state.IsNull() || str(attrs(state)["id"]) == "" || !state.IsFullyKnown() {
			t.Errorf("%s: err=%q state=%v", name, e, state)
		}
	}
}

func TestCreateThatCannotBeListedSaysHowToRecover(t *testing.T) {
	h, c := adv(t)
	c.failList = true
	if _, e := h.apply(h.plan(h.null(), vals{"name": "a"})); !strings.Contains(e, "Import it") {
		t.Fatal(e)
	}
}

func TestCreateDoesNotAdoptAnotherMachine(t *testing.T) {
	h, c := adv(t)
	c.vms["aaa"] = map[string]any{"id": "aaa", "name": "a", "inventory_source": "kubevirt", "observed_state": "running", "vcpus": 1}
	if id := str(attrs(h.create(vals{"name": "a"}))["id"]); id == "aaa" {
		t.Fatal("recorded somebody else's machine")
	}
}

func TestDeleteFailureIsReported(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a"})
	c.failTask = "vm.delete"
	if e := h.destroy(state); !strings.Contains(e, "agent said no") {
		t.Fatal(e)
	}
}

func TestDeleteOfMissingOrGoneMachineSucceeds(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a"})
	c.set(state, "observed_state", "missing")
	for range 2 {
		if e := h.destroy(state); e != "" {
			t.Fatal(e)
		}
	}
}

func TestReadErrorsKeepState(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a"})
	c.failRoute = "GET /" + str(attrs(state)["id"])
	if got, e := h.refresh(state); e == "" || got.IsNull() {
		t.Fatal(e, got)
	}
}

func TestTagPatchFailureKeepsOldState(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a", "tags": []string{"old"}})
	c.failRoute = "PATCH /" + str(attrs(state)["id"])
	if got, e := h.apply(h.plan(state, vals{"name": "a", "tags": []string{"new"}})); e == "" || !got.Equal(state) {
		t.Fatal(e, got)
	}
}

func TestTagsAreRecordedWhenPowerFails(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a", "tags": []string{"old"}})
	c.failTask = "vm.power"
	c.ignoreShutdown = true
	got, e := h.apply(h.plan(state, vals{"name": "a", "tags": []string{"new"}, "desired_state": "stopped"}))
	if e == "" || attrs(got)["tags"].Equal(attrs(state)["tags"]) {
		t.Fatal(e, got)
	}
}

func TestFailedShutdownIsRetried(t *testing.T) {
	h, c := adv(t)
	cfg := vals{"name": "a", "desired_state": "stopped"}
	state := h.create(vals{"name": "a"})
	c.failTask = "vm.power"
	got, e := h.apply(h.plan(state, cfg))
	if e == "" {
		t.Fatal("want an error")
	}
	c.failTask = ""
	got, _ = h.refresh(got)
	h.mustApply(h.plan(got, cfg))
	if obs := c.vms[str(attrs(state)["id"])]["observed_state"]; obs != "shutoff" {
		t.Fatal(obs)
	}
}

func TestShutdownIgnoredByGuestTimesOutWithoutPowerOff(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a"})
	c.ignoreShutdown = true
	_, e := h.apply(h.plan(state, vals{"name": "a", "desired_state": "stopped"}))
	if !strings.Contains(e, "still running") || len(c.sent("POST /api/v1/vms/"+str(attrs(state)["id"])+"/stop")) > 0 {
		t.Fatal(e)
	}
}

func TestStuckTaskTimesOut(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a"})
	c.stuck = true
	if e := h.destroy(state); !strings.Contains(e, "deadline") {
		t.Fatal(e)
	}
}

// ── input, import, data sources ─────────────────────────────────────────────

func TestBadValuesAreRejected(t *testing.T) {
	h, _ := adv(t)
	for _, set := range []vals{
		{"vcpus": 0}, {"vcpus": -1}, {"desired_state": "Stopped"}, {"desired_state": "paused"}, {"desired_state": ""},
		{"memory": "lots"}, {"memory": "0"}, {"disk_size": "1.5Gi"}, {"disk_size": "500Mi"}, {"disk_size": "-1"},
	} {
		set["name"] = "a"
		r, err := h.server.ValidateResourceConfig(context.Background(), &tfprotov6.ValidateResourceConfigRequest{
			TypeName: "machina_vm", Config: h.dynamic(h.object(h.vmSchema(), set))})
		if err != nil {
			t.Fatal(err)
		}
		if errorText(r.Diagnostics) == "" {
			t.Errorf("%s accepted", fmt.Sprint(set))
		}
	}
}

func TestImport(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "a"})
	h.private = nil
	imp, e := h.refresh(h.object(h.vmSchema(), vals{"id": str(attrs(state)["id"])}))
	if e != "" || !h.noChange(h.plan(imp, vals{"name": "a"})) {
		t.Fatal(e, imp)
	}
	// What the controller does not report is recorded as written, without touching the machine.
	cfg := vals{"name": "a", "disk_size": "40Gi", "storage_class": "gold", "network": "lan"}
	p := h.plan(imp, cfg)
	if r := p.replaces(); len(r) > 0 {
		t.Fatal(r)
	}
	h.mustApply(p)
	if len(c.sent("POST /api/v1/vms/"+str(attrs(state)["id"])+"/disks")) > 0 {
		t.Fatal("resized an imported disk whose size was unknown")
	}
	for attr, v := range map[string]any{"memory": "8Gi", "vcpus": 8, "project": "x", "name": "b"} {
		if len(h.plan(imp, vals{"name": "a", attr: v}).replaces()) == 0 {
			t.Errorf("%s change after import should replace", attr)
		}
	}
	got, e := h.refresh(h.object(h.vmSchema(), vals{"id": "nope"}))
	if e != "" || !got.IsNull() {
		t.Fatal(e, got)
	}
}

func TestEmptyListsAreNotNull(t *testing.T) {
	h, _ := adv(t)
	if v := h.data("machina_vms", vals{})["vms"]; v.IsNull() {
		t.Error("vms is null")
	}
}
