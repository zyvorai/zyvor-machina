-- Cloud facts an agent reports about its host (DMI + the provider's metadata service). Empty for hosts that are not
-- on a recognised public cloud. They double as placement labels (cloud/provider, cloud/region, cloud/zone).
ALTER TABLE hosts ADD COLUMN cloud_provider TEXT NOT NULL DEFAULT '';
ALTER TABLE hosts ADD COLUMN cloud_region TEXT NOT NULL DEFAULT '';
ALTER TABLE hosts ADD COLUMN cloud_zone TEXT NOT NULL DEFAULT '';
ALTER TABLE hosts ADD COLUMN cloud_instance_type TEXT NOT NULL DEFAULT '';
ALTER TABLE hosts ADD COLUMN cloud_instance_id TEXT NOT NULL DEFAULT '';
ALTER TABLE hosts ADD COLUMN cloud_spot BOOLEAN NOT NULL DEFAULT FALSE;
