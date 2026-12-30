-- "Incremental" backups never recorded only changes: each file is a full copy. Label them so.
UPDATE backup_records
   SET backup_type = 'full',
       message = COALESCE(message || '; ', '') || 'was labelled incremental by an older version; the file holds a full copy'
 WHERE backup_type = 'incremental';
UPDATE backup_schedules SET backup_type = 'full' WHERE backup_type = 'incremental';
