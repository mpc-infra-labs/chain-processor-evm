CREATE USER "chain-processor" ENCRYPTED PASSWORD '(password)';

-- /* CREATE SCHEMA, TABLES, SEQUENCES */

GRANT CONNECT ON DATABASE "chain-processor" TO "chain-processor";

GRANT USAGE ON schema "chain" TO "chain-processor";
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA "chain" TO "chain-processor";
