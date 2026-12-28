ALTER TABLE cases
    ADD COLUMN message_template text CHECK (message_template <> '');
