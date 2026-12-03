-- W5 (workbook section 2): modifier groups v2. Until now a
-- group was single-select and always required exactly one
-- pick. Groups now carry a selection kind and optional
-- min/max pick counts, and each item attachment says
-- whether the group is required on that item.
--
-- Defaults reproduce today's behaviour exactly: every
-- existing group is 'single' with no limits, and every
-- existing attachment is required.

ALTER TABLE option_groups
    ADD COLUMN selection_kind TEXT NOT NULL DEFAULT 'single';

ALTER TABLE option_groups
    ADD CONSTRAINT option_groups_selection_kind_check
    CHECK (selection_kind IN ('single', 'multi'));

ALTER TABLE option_groups ADD COLUMN min_select INTEGER;
ALTER TABLE option_groups ADD COLUMN max_select INTEGER;

ALTER TABLE item_option_attachments
    ADD COLUMN is_required BOOLEAN NOT NULL DEFAULT true;
