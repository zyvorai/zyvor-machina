// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

package provider

import (
	"context"
	"errors"
	"fmt"
	"net/url"
	"slices"
	"strings"

	"github.com/hashicorp/terraform-plugin-framework/datasource"
	"github.com/hashicorp/terraform-plugin-framework/datasource/schema"
	"github.com/hashicorp/terraform-plugin-framework/types"
	"github.com/zyvorai/zyvor-machina/sdk/go/machina"
)

// templateExists fails early: the controller accepts an unknown template and only the build task fails.
func (r *vmResource) templateExists(ctx context.Context, ref string) error {
	all, err := r.client.ListTemplates(ctx, "")
	if err != nil {
		return fmt.Errorf("listing templates: %w", err)
	}
	name, version, pinned := strings.Cut(ref, "@")
	if !slices.ContainsFunc(all, func(t machina.Template) bool { return t.Name == name && (!pinned || t.Version == version) }) {
		return fmt.Errorf("there is no template %q; see the machina_templates data source", ref)
	}
	return nil
}

// noLeftoverDisk refuses to build from a template where a disk file named after the machine is already there. The
// controller calls the disk <name>.qcow2 and keeps it when a machine is deleted; asked to build the same name from a
// template, the agent deletes that file. It looks in the storage pools of the host, or of every online host when the
// scheduler chooses, and refuses whenever it cannot look. A disk directory that is not a storage pool is not seen.
func (r *vmResource) noLeftoverDisk(ctx context.Context, name, hostID string) error {
	hosts := []string{hostID}
	if hostID == "" {
		all, err := r.client.ListHosts(ctx)
		if err != nil {
			return fmt.Errorf("listing hosts: %w", err)
		}
		hosts = nil
		for _, h := range all {
			if h.State == "online" {
				hosts = append(hosts, h.ID)
			}
		}
		if len(hosts) == 0 {
			return errors.New("no host is online to check for a leftover disk")
		}
	}
	var registered []struct {
		ID   string `json:"id"`
		Name string `json:"name"`
	}
	if err := r.client.Do(ctx, "GET", "/api/v1/storage/pools", nil, nil, &registered); err != nil {
		return fmt.Errorf("listing storage pools: %w", err)
	}
	file := name + ".qcow2"
	for _, host := range hosts {
		query := url.Values{"host_id": {host}}
		var live struct {
			Pools []struct {
				Name  string `json:"name"`
				State string `json:"state"`
			} `json:"pools"`
		}
		if err := r.client.Do(ctx, "GET", "/api/v1/storage/pools/live", query, nil, &live); err != nil {
			return fmt.Errorf("listing the storage pools of host %s: %w", host, err)
		}
		looked := 0
		for _, p := range live.Pools {
			if p.State == "inactive" {
				continue
			}
			id := ""
			for _, reg := range registered {
				if reg.Name == p.Name {
					id = reg.ID
				}
			}
			if id == "" {
				return fmt.Errorf("the controller does not know storage pool %q of host %s, so it cannot be checked. "+
					"Run Discover under Storage pools, then apply again", p.Name, host)
			}
			var out struct {
				Volumes []struct {
					Name string `json:"name"`
					Path string `json:"path"`
				} `json:"volumes"`
			}
			if err := r.client.Do(ctx, "GET", "/api/v1/storage/pools/"+url.PathEscape(id)+"/volumes", query, nil, &out); err != nil {
				return fmt.Errorf("listing storage pool %q of host %s: %w", p.Name, host, err)
			}
			for _, v := range out.Volumes {
				if v.Name == file {
					return fmt.Errorf("%s already exists on host %s, and building from a template would delete it. "+
						"To boot that disk, remove template from the configuration; to start from the image, "+
						"move the file away (or delete it) on the host, or use another name", v.Path, host)
				}
			}
			looked++
		}
		if looked == 0 {
			return fmt.Errorf("host %s has no active storage pool to check for a leftover %s. "+
				"Define one for the disk directory and run Discover under Storage pools", host, file)
		}
	}
	return nil
}

// ── machina_templates ───────────────────────────────────────────────────────

func NewTemplatesDataSource() datasource.DataSource { return &templatesDataSource{} }

type templatesDataSource struct{ client *machina.Client }

type templateItem struct {
	ID          types.String `tfsdk:"id"`
	Name        types.String `tfsdk:"name"`
	Version     types.String `tfsdk:"version"`
	Ref         types.String `tfsdk:"ref"`
	OSFamily    types.String `tfsdk:"os_family"`
	Category    types.String `tfsdk:"category"`
	Description types.String `tfsdk:"description"`
	CloudInit   types.Bool   `tfsdk:"cloud_init"`
}

type templatesModel struct {
	Project   types.String   `tfsdk:"project"`
	Templates []templateItem `tfsdk:"templates"`
}

func (d *templatesDataSource) Metadata(_ context.Context, req datasource.MetadataRequest, resp *datasource.MetadataResponse) {
	resp.TypeName = req.ProviderTypeName + "_templates"
}

func (d *templatesDataSource) Schema(_ context.Context, _ datasource.SchemaRequest, resp *datasource.SchemaResponse) {
	computed := schema.StringAttribute{Computed: true}
	resp.Schema = schema.Schema{
		Description: "OS images machines can be created from. Listed is not the same as downloaded on a host.",
		Attributes: map[string]schema.Attribute{
			"project": schema.StringAttribute{Optional: true, Description: "Only the images this project may use."},
			"templates": schema.ListNestedAttribute{Computed: true, NestedObject: schema.NestedAttributeObject{Attributes: map[string]schema.Attribute{
				"id": computed, "name": computed, "version": computed,
				"ref":       schema.StringAttribute{Computed: true, Description: "name@version, for machina_vm's template."},
				"os_family": computed, "category": computed, "description": computed,
				"cloud_init": schema.BoolAttribute{Computed: true, Description: "Whether the image applies cloud-init settings."},
			}}},
		},
	}
}

func (d *templatesDataSource) Configure(_ context.Context, req datasource.ConfigureRequest, resp *datasource.ConfigureResponse) {
	if c, ok := req.ProviderData.(*machina.Client); ok {
		d.client = c
	}
}

func (d *templatesDataSource) Read(ctx context.Context, req datasource.ReadRequest, resp *datasource.ReadResponse) {
	var m templatesModel
	resp.Diagnostics.Append(req.Config.Get(ctx, &m)...)
	all, err := d.client.ListTemplates(ctx, m.Project.ValueString())
	if err != nil {
		resp.Diagnostics.AddError("Listing templates failed", err.Error())
		return
	}
	m.Templates = []templateItem{}
	for _, t := range all {
		m.Templates = append(m.Templates, templateItem{
			ID: types.StringValue(t.ID), Name: types.StringValue(t.Name), Version: types.StringValue(t.Version),
			Ref: types.StringValue(t.Ref()), OSFamily: types.StringPointerValue(t.OSFamily), Category: types.StringValue(t.Category),
			Description: types.StringValue(t.Description), CloudInit: types.BoolValue(t.CloudInit),
		})
	}
	resp.Diagnostics.Append(resp.State.Set(ctx, &m)...)
}
