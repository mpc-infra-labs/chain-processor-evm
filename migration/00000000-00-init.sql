BEGIN TRANSACTION;

CREATE SCHEMA "chain";

CREATE TABLE "chain"."transaction"
(
    "id"   uuid    PRIMARY KEY,
    "generation" BIGINT NOT NULL DEFAULT 1,
    "order_no"   TEXT NOT NULL,

    "status" TEXT NOT NULL,

    "chain_id"   TEXT NOT NULL,
    "from_address" TEXT,
    "to_address"   TEXT  NOT NULL,
    "amount_wei"   TEXT, -- 这里可以考略用 NUMERIC(78, 0), 方便后续基于数据库维度的计算，uint256 最大值是 2^256-1 目前先简化--
    "max_fee_per_gas" TEXT,
    "max_priority_fee_per_gas" TEXT,
    "nonce" BIGINT,

    "signature_r" TEXT,
    "signature_s" TEXT,
    "signature_v" BIGINT,
    "tx_hash" TEXT,
    "notify_status" TEXT NOT NULL DEFAULT 'PENDING',
    "revert_reason" TEXT,

    "payload_hash" TEXT,
    "payload" TEXT,
    "create_time" TIMESTAMP WITH TIME ZONE NOT NULL,
    "update_time" TIMESTAMP WITH TIME ZONE NOT NULL,
    "service"     TEXT
);

CREATE UNIQUE INDEX "transaction_idx_order_no" 
    ON "chain"."transaction" ("order_no");

CREATE INDEX "transaction_from_address_status" 
    ON "chain"."transaction" ("from_address", "status", "create_time");

COMMIT;