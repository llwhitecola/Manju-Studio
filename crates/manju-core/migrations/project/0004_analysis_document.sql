ALTER TABLE book_analyses ADD COLUMN document_id TEXT REFERENCES source_documents(id) ON DELETE SET NULL;

-- Only projects with a single source version have unambiguous legacy overviews.
UPDATE book_analyses
SET document_id = (
    SELECT CASE WHEN COUNT(*) = 1 THEN MIN(id) END
    FROM source_documents WHERE project_id = book_analyses.project_id
);

CREATE INDEX idx_book_analyses_document ON book_analyses (document_id, analysis_version DESC);
