-- Pools with the same backing_id share one filesystem; totals count it once.
ALTER TABLE storage_pools ADD COLUMN backing_id TEXT;
