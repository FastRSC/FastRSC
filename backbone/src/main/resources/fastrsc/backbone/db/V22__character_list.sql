-- The staff pages' list of a realm's characters (StaffReads.characters): newest made first, a page at a time from the
-- last row shown, each page a walk back from the index's end. No save changes these columns, so saves stay heap-only.
CREATE INDEX characters_realm_created ON characters (realm, created_ws, id);
