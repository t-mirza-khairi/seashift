ALTER TABLE participants
    ADD CONSTRAINT participants_operator_id_id_key UNIQUE
(operator_id, id);

CREATE TABLE option_links (
    token_hash text PRIMARY KEY,
    operator_id uuid NOT NULL REFERENCES operators (id),
    case_id uuid NOT NULL,
    participant_id uuid NOT NULL,
    allowed_choices text[]NOT NULL CHECK (
        cardinality(allowed_choices) > 0 AND
        allowed_choices <@ ARRAY['join', 'voucher', 'refund']
    ),
    refund_amount bigint NOT NULL CHECK (refund_amount >= 0),
    voucher_amount bigint NOT NULL check (voucher_amount >= 0),
    voucher_valid_until date NOT NULL,
    default_choice text NOT NULL,
    expires_at timestamptz NOT NULL,
    choice text,
    is_default boolean NOT NULL DEFAULT false,
    chosen_at timestamptz,
    UNIQUE (case_id, participant_id),
    FOREIGN KEY (operator_id, case_id) REFERENCES cases (operator_id, id),
    FOREIGN KEY (operator_id, participant_id) REFERENCES participants (operator_id, id),
    CHECK (default_choice = ANY (allowed_choices)),
    CHECK (choice = ANY (allowed_choices)),
    CHECK ((choice IS NULL) = (chosen_at IS NULL))
);

CREATE TABLE outbox_messages (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    case_id uuid NOT NULL,
    participant_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('initial', 'reminder')),
    whatsapp text NOT NULL,
    body text NOT NULL CHECK (body <> ''),
    sent_at timestamptz,
    sent_by uuid REFERENCES users (id),
    UNIQUE (case_id, participant_id, kind),
    FOREIGN KEY (operator_id, case_id) REFERENCES cases (operator_id, id),
    FOREIGN KEY (operator_id, participant_id) REFERENCES participants (operator_id, id),
    CHECK ((sent_at IS NULL) = (sent_by IS NULL))
);

CREATE TABLE refund_obligations (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    case_id uuid NOT NULL,
    participant_id uuid NOT NULL,
    amount bigint NOT NULL CHECK (amount >= 0),
    paid_at timestamptz,
    paid_by uuid REFERENCES users (id),
    UNIQUE (case_id, participant_id),
    FOREIGN KEY (operator_id, case_id) REFERENCES cases (operator_id, id),
    FOREIGN KEY (operator_id, participant_id) REFERENCES participants (operator_id, id),
    CHECK ((paid_at IS NULL) = (paid_by IS NULL))
);

CREATE TABLE vouchers (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL REFERENCES operators (id),
    case_id uuid NOT NULL,
    participant_id uuid NOT NULL,
    code text NOT NULL UNIQUE,
    amount bigint NOT NULL CHECK (amount >= 0),
    valid_until date NOT NULL,
    UNIQUE (case_id, participant_id),
    FOREIGN KEY (operator_id, case_id) REFERENCES cases (operator_id, id),
    FOREIGN KEY (operator_id, participant_id) REFERENCES participants (operator_id, id)
);