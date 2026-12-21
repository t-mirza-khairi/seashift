CREATE TABLE agent_messages
(
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    operator_id uuid NOT NULL,
    case_id uuid NOT NULL,
    seq integer NOT NULL CHECK ( seq > 0 ),
    role TEXT NOT NULL CHECK ( role IN ('user', 'assistant', 'tool') ),
    content jsonb NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (case_id, seq)
);

CREATE INDEX agent_messages_operator_case_seq
ON agent_messages (operator_id, case_id, seq);