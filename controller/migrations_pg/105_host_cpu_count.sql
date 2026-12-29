-- Logical CPUs the agent reports, so VM placement can count CPU reserved by apps. 0 until the host reports it.
ALTER TABLE hosts ADD COLUMN cpu_count INTEGER NOT NULL DEFAULT 0;
