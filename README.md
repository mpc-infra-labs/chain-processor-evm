# chain-processor

## Environment variables

## Getting started

1. Setup DB
```
sea-orm-cli migrate init
sea-orm-cli migrate generate create_transactions_table
sea-orm-cli migrate up
```
2. Setup gRPC