// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Image and cloud-init tests. The fake controller in regression_test.go follows spec/src/vm.rs (field names),
// agent/src/libvirt_ops.rs apply_vm (a leftover disk is deleted when a template is given) and
// controller/src/api/storage.rs (the answers about pools).
package provider

import (
	"context"
	"strings"
	"testing"

	"github.com/hashicorp/terraform-plugin-go/tfprotov6"
	"github.com/hashicorp/terraform-plugin-go/tftypes"
)

const img = "ubuntu-24.04@1.0.0"

func fullVM(extra ...vals) vals {
	v := vals{"name": "web-1", "template": img, "cloud_init_user": "ops", "ssh_public_key": "ssh-ed25519 AAAA k",
		"user_data": "#cloud-config\n# secret-token\n"}
	for _, e := range extra {
		for k, x := range e {
			if x == nil {
				delete(v, k)
			} else {
				v[k] = x
			}
		}
	}
	return v
}

func TestCreateSendsTemplateAndCloudInit(t *testing.T) {
	h, c := adv(t)
	state := h.create(fullVM())
	if c.disks["web-1"] != "20Gi from "+img {
		t.Fatalf("disk not built from the image: %q", c.disks["web-1"])
	}
	want := map[string]string{"user": "ops", "ssh_pubkey": "ssh-ed25519 AAAA k", "user_data": "#cloud-config\n# secret-token\n"}
	for k, v := range want {
		if c.cloudInit[k] != v {
			t.Errorf("cloud_init.%s = %q, want %q", k, c.cloudInit[k], v)
		}
	}
	if str(attrs(state)["template"]) != img {
		t.Fatalf("template not recorded: %v", state)
	}
	if p := h.plan(state, fullVM()); !h.noChange(p) {
		t.Fatalf("second plan is not clean: %v", p.replaces())
	}
}

func TestCreateWithoutImageSendsNeitherAndAsksNothingNew(t *testing.T) {
	h, c := adv(t)
	h.create(vals{"name": "a"})
	for _, call := range c.calls {
		if strings.Contains(call, "template") || strings.Contains(call, "cloud_init") || strings.Contains(call, "storage/pools") {
			t.Fatalf("unexpected: %s", call)
		}
	}
}

func TestOnlyTheCloudInitSettingsGivenAreSent(t *testing.T) {
	h, c := adv(t)
	h.create(vals{"name": "a", "template": img, "ssh_public_key": "k"})
	if len(c.cloudInit) != 1 || c.cloudInit["ssh_pubkey"] != "k" {
		t.Fatalf("sent %v", c.cloudInit)
	}
}

func TestUserDataIsSensitiveAndNeverQuoted(t *testing.T) {
	h, c := adv(t)
	for _, a := range h.vmSchema().Block.Attributes {
		if a.Name == "user_data" && !a.Sensitive {
			t.Fatal("user_data is not sensitive")
		}
	}
	for _, data := range []string{"secret-token" + strings.Repeat("x", maxUserData), "secret-token\x00", "  "} {
		_, e := h.validate(vals{"name": "a", "user_data": data})
		if e == "" || strings.Contains(e, "secret-token") {
			t.Errorf("want a rejection that does not quote the data, got %q", e)
		}
	}
	if _, e := h.validate(vals{"name": "a", "user_data": strings.Repeat("x", maxUserData)}); e != "" {
		t.Fatal(e)
	}
	c.failRoute = "POST /api/v1/vms"
	null := h.null()
	_, e := h.apply(h.plan(null, fullVM()))
	if e == "" || strings.Contains(e, "secret-token") {
		t.Fatalf("error leaks user data or is missing: %q", e)
	}
}

func TestUnknownTemplateStopsBeforeCreating(t *testing.T) {
	h, c := adv(t)
	for _, ref := range []string{"nope", "ubuntu-24.04@9"} {
		_, e := h.apply(h.plan(h.null(), vals{"name": "a", "template": ref}))
		if !strings.Contains(e, "no template") || len(c.vms) != 0 {
			t.Errorf("%s: %q, %d machines", ref, e, len(c.vms))
		}
	}
	h.create(vals{"name": "a", "template": "ubuntu-24.04"})
}

func TestLeftoverDiskIsNeverOverwritten(t *testing.T) {
	for _, host := range []string{"", "h1"} {
		h, c := adv(t)
		c.disks["web-1"] = "precious"
		set := fullVM()
		if host != "" {
			set["host_id"] = host
		}
		_, e := h.apply(h.plan(h.null(), set))
		if !strings.Contains(e, "would delete it") || c.disks["web-1"] != "precious" || c.requested() {
			t.Fatalf("host %q: %q, disk %q", host, e, c.disks["web-1"])
		}
		// Without the image the same disk boots.
		h.create(vals{"name": "web-1"})
		if c.disks["web-1"] != "precious" {
			t.Fatalf("disk %q", c.disks["web-1"])
		}
	}
}

func TestCreateIsRefusedWhenDisksCannotBeChecked(t *testing.T) {
	for name, breakIt := range map[string]func(*ctl){
		"volume listing fails":  func(c *ctl) { c.failRoute = "GET /volumes" },
		"live pool query fails": func(c *ctl) { c.failRoute = "GET /storage/pools/live" },
		"pool list fails":       func(c *ctl) { c.failRoute = "GET /storage/pools" },
		"template list fails":   func(c *ctl) { c.failRoute = "GET /templates" },
		"pool not discovered":   func(c *ctl) { c.unregistered = true },
		"no pool on the host":   func(c *ctl) { c.noPools = true },
		"only an inactive pool": func(c *ctl) { c.poolState = "inactive" },
		"no host is online":     func(c *ctl) { c.offline = true },
	} {
		h, c := adv(t)
		breakIt(c)
		if _, e := h.apply(h.plan(h.null(), fullVM())); e == "" || c.requested() {
			t.Errorf("%s: machine requested anyway (%q)", name, e)
		}
	}
}

// A replacement that keeps the name would delete the disk of a machine that has a template.
func TestSameNameReplacementWithTemplateFailsThePlan(t *testing.T) {
	h, c := adv(t)
	state := h.create(fullVM())
	for attr, v := range map[string]any{"vcpus": 8, "memory": "8Gi", "network": "lan", "storage_class": "gold", "project": "other"} {
		if _, e := h.check(state, fullVM(vals{attr: v})); !strings.Contains(e, "erase the disk") {
			t.Errorf("%s: %q", attr, e)
		}
	}
	// Removing the image keeps the disk, so the same change is allowed and the disk survives it.
	p := h.plan(state, fullVM(vals{"vcpus": 8, "template": nil}))
	if len(p.replaces()) == 0 {
		t.Fatal("want a replacement")
	}
	before := c.disks["web-1"]
	if e := h.destroy(state); e != "" {
		t.Fatal(e)
	}
	h.create(fullVM(vals{"vcpus": 8, "template": nil}))
	if c.disks["web-1"] != before {
		t.Fatalf("disk changed: %q", c.disks["web-1"])
	}
}

// -replace and tainted machines reach Create without ModifyPlan seeing the old state.
func TestForcedReplacementKeepsTheDisk(t *testing.T) {
	h, c := adv(t)
	state := h.create(fullVM())
	if e := h.destroy(state); e != "" {
		t.Fatal(e)
	}
	_, e := h.apply(h.plan(h.null(), fullVM()))
	if !strings.Contains(e, "would delete it") || c.disks["web-1"] != "20Gi from "+img {
		t.Fatalf("%q, disk %q", e, c.disks["web-1"])
	}
}

func TestImageAndCloudInitCannotChangeInPlace(t *testing.T) {
	h, _ := adv(t)
	state := h.create(fullVM())
	for _, a := range []string{"template", "cloud_init_user", "ssh_public_key", "user_data"} {
		p, e := h.check(state, fullVM(vals{a: "debian-13@1.0.0"}))
		if !strings.Contains(e, "cannot change") || len(p.replaces()) != 0 || strings.Contains(e, "secret-token") {
			t.Errorf("%s: %q %v", a, e, p.replaces())
		}
	}
	// A new name is a new machine, which takes the new image.
	p, e := h.check(state, fullVM(vals{"name": "web-2", "template": "debian-13@1.0.0"}))
	if e != "" || len(p.replaces()) == 0 {
		t.Fatalf("%q %v", e, p.replaces())
	}
}

func TestExistingAndImportedMachinesAreNotTouched(t *testing.T) {
	h, c := adv(t)
	state := h.create(vals{"name": "web-1"}) // as made by the provider before these attributes existed
	if p := h.plan(state, vals{"name": "web-1"}); !h.noChange(p) {
		t.Fatal("upgrading changes the plan")
	}
	p, _ := h.check(state, fullVM())
	if e := errorText(p.response.Diagnostics); e != "" || len(p.replaces()) != 0 {
		t.Fatalf("adding the attributes: %q %v", e, p.replaces())
	}
	if !strings.Contains(allText(p.response.Diagnostics), "Not applied") {
		t.Fatal("no warning that nothing is applied")
	}
	calls := len(c.calls)
	state = h.mustApply(p)
	for _, call := range c.calls[calls:] {
		if !strings.HasPrefix(call, "GET /api/v1/vms/") {
			t.Fatalf("recording the settings called %s", call)
		}
	}
	if p := h.plan(state, fullVM()); !h.noChange(p) {
		t.Fatal("not clean after recording")
	}
	// Removing them again changes nothing on the machine either.
	state = h.mustApply(h.plan(state, vals{"name": "web-1"}))
	if !attrs(state)["template"].Equal(tftypes.NewValue(tftypes.String, nil)) {
		t.Fatalf("template still recorded: %v", state)
	}
}

func TestDriftOfAMachineWithAnImageIsStillOnlyAWarning(t *testing.T) {
	h, c := adv(t)
	state := h.create(fullVM(vals{"vcpus": 2}))
	c.set(state, "vcpus", 6)
	state, _ = h.refresh(state)
	p, _ := h.check(state, fullVM(vals{"vcpus": 2}))
	if e := errorText(p.response.Diagnostics); e != "" || len(p.replaces()) != 0 {
		t.Fatalf("%q %v", e, p.replaces())
	}
}

func TestTemplatesDataSource(t *testing.T) {
	h, _ := adv(t)
	var list []tftypes.Value
	_ = h.data("machina_templates", vals{})["templates"].As(&list)
	if len(list) != 2 || str(attrs(list[0])["ref"]) != img {
		t.Fatalf("%v", list)
	}
}

// validate returns the config and its errors.
func (h *harness) validate(set vals) (tftypes.Value, string) {
	h.t.Helper()
	config := h.object(h.vmSchema(), set)
	r, err := h.server.ValidateResourceConfig(context.Background(), &tfprotov6.ValidateResourceConfigRequest{
		TypeName: "machina_vm", Config: h.dynamic(config),
	})
	if err != nil {
		h.t.Fatal(err)
	}
	return config, errorText(r.Diagnostics)
}
