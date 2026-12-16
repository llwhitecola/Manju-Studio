ALTER TABLE episodes ADD COLUMN reviewed_script_version_id TEXT REFERENCES script_versions(id) ON DELETE SET NULL;
