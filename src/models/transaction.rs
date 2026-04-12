use chrono::Utc;
use sea_orm::Set;
use sea_orm::entity::prelude::*;
use uuid::Uuid;

use crate::proto::{
    AssembleEvmTxResponse, ContractCallAction, Erc20ApproveAction, Erc20TransferAction,
    GetEvmTxResponse, NativeTransferAction, TxType, assemble_evm_tx_response, get_evm_tx_response,
};
use crate::types::notification_status::NotificationStatus;
use crate::types::transaction_status::TransactionStatus;
use crate::types::tx_type::DbTxType;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(schema_name = "chain", table_name = "transaction")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    #[sea_orm(version)]
    pub generation: i64,
    #[sea_orm(unique)]
    pub order_no: String,
    pub status: String,

    pub chain_id: String,
    pub from_address: Option<String>,
    pub recipient_address: String,
    pub value: String,
    pub r#type: String,
    pub spender_address: Option<String>,
    pub token_address: Option<String>,
    pub token_amount: Option<String>,
    pub token_decimals: Option<i32>,
    pub data: Option<String>,
    pub meta: Option<String>,
    pub gas_limit: Option<i64>,
    pub max_fee_per_gas: Option<String>,
    pub max_priority_fee_per_gas: Option<String>,

    pub nonce: Option<i64>,

    pub signature_r: Option<String>,
    pub signature_s: Option<String>,
    pub signature_v: Option<i64>,
    pub tx_hash: Option<String>,
    pub notify_status: String,
    pub revert_reason: Option<String>,

    pub payload_hash: Option<String>,
    pub payload: Option<String>,
    pub create_time: DateTimeWithTimeZone,
    pub update_time: DateTimeWithTimeZone,
    pub service: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Model {
    pub fn format(self) -> AssembleEvmTxResponse {
        let to_ts = |dt: chrono::DateTime<chrono::FixedOffset>| prost_types::Timestamp {
            seconds: dt.timestamp(),
            nanos: dt.timestamp_subsec_nanos() as i32,
        };
        let tx_type = DbTxType::from_db(&self.r#type);
        let action = to_assemble_action(&self, tx_type);
        AssembleEvmTxResponse {
            tx_id: self.id.to_string(),
            order_no: self.order_no,
            status: self.status,
            chain_id: self.chain_id.parse::<u64>().unwrap_or(0),
            from_address: self.from_address.unwrap_or_default(),
            r#type: to_proto_type(tx_type) as i32,
            action: Some(action),
            max_fee_per_gas: self.max_fee_per_gas,
            max_priority_fee_per_gas: self.max_priority_fee_per_gas,
            nonce: self.nonce.unwrap_or(0) as u64,
            payload_hash: self.payload_hash.unwrap_or_default(),
            create_time: Some(to_ts(self.create_time)),
            update_time: Some(to_ts(self.update_time)),
            service: self.service.unwrap_or_default(),
        }
    }

    pub fn format_for_get(self) -> GetEvmTxResponse {
        let to_ts = |dt: chrono::DateTime<chrono::FixedOffset>| prost_types::Timestamp {
            seconds: dt.timestamp(),
            nanos: dt.timestamp_subsec_nanos() as i32,
        };
        let tx_type = DbTxType::from_db(&self.r#type);
        let action = to_get_action(&self, tx_type);
        GetEvmTxResponse {
            tx_id: self.id.to_string(),
            order_no: self.order_no,
            status: self.status,
            chain_id: self.chain_id,
            from_address: self.from_address.unwrap_or_default(),
            r#type: to_proto_type(tx_type) as i32,
            action: Some(action),
            max_fee_per_gas: self.max_fee_per_gas.unwrap_or_default(),
            max_priority_fee_per_gas: self.max_priority_fee_per_gas.unwrap_or_default(),
            nonce: self.nonce.unwrap_or(0) as u64,
            payload_hash: self.payload_hash.unwrap_or_default(),
            payload: self.payload.unwrap_or_default(),
            tx_hash: self.tx_hash.unwrap_or_default(),
            signature_r: self.signature_r.unwrap_or_default(),
            signature_s: self.signature_s.unwrap_or_default(),
            signature_v: self.signature_v.unwrap_or(0),
            notify_status: self.notify_status,
            revert_reason: self.revert_reason.unwrap_or_default(),
            create_time: Some(to_ts(self.create_time)),
            update_time: Some(to_ts(self.update_time)),
            service: self.service.unwrap_or_default(),
        }
    }
}

fn to_proto_type(tx_type: DbTxType) -> TxType {
    match tx_type {
        DbTxType::NativeTransfer => TxType::NativeTransfer,
        DbTxType::Erc20Transfer => TxType::Erc20Transfer,
        DbTxType::Erc20Approve => TxType::Erc20Approve,
        DbTxType::ContractCall => TxType::ContractCall,
    }
}

fn to_assemble_action(model: &Model, tx_type: DbTxType) -> assemble_evm_tx_response::Action {
    match tx_type {
        DbTxType::NativeTransfer => {
            assemble_evm_tx_response::Action::NativeTransfer(NativeTransferAction {
                to_address: model.recipient_address.clone(),
                amount_wei: model.value.clone(),
            })
        }
        DbTxType::Erc20Transfer => {
            assemble_evm_tx_response::Action::Erc20Transfer(Erc20TransferAction {
                token_address: model.token_address.clone().unwrap_or_default(),
                to_address: model.recipient_address.clone(),
                amount: model.token_amount.clone().unwrap_or_default(),
                token_decimals: model.token_decimals.map(|v| v as u32),
            })
        }
        DbTxType::Erc20Approve => {
            assemble_evm_tx_response::Action::Erc20Approve(Erc20ApproveAction {
                token_address: model.token_address.clone().unwrap_or_default(),
                spender_address: model.spender_address.clone().unwrap_or_default(),
                amount: model.token_amount.clone().unwrap_or_default(),
                token_decimals: model.token_decimals.map(|v| v as u32),
            })
        }
        DbTxType::ContractCall => assemble_evm_tx_response::Action::ContractCall(
            ContractCallAction {
                to_address: model.recipient_address.clone(),
                data: model.data.clone().unwrap_or_default(),
                value_wei: model.value.clone(),
            },
        ),
    }
}

fn to_get_action(model: &Model, tx_type: DbTxType) -> get_evm_tx_response::Action {
    match tx_type {
        DbTxType::NativeTransfer => get_evm_tx_response::Action::NativeTransfer(
            NativeTransferAction {
                to_address: model.recipient_address.clone(),
                amount_wei: model.value.clone(),
            },
        ),
        DbTxType::Erc20Transfer => get_evm_tx_response::Action::Erc20Transfer(Erc20TransferAction {
            token_address: model.token_address.clone().unwrap_or_default(),
            to_address: model.recipient_address.clone(),
            amount: model.token_amount.clone().unwrap_or_default(),
            token_decimals: model.token_decimals.map(|v| v as u32),
        }),
        DbTxType::Erc20Approve => get_evm_tx_response::Action::Erc20Approve(Erc20ApproveAction {
            token_address: model.token_address.clone().unwrap_or_default(),
            spender_address: model.spender_address.clone().unwrap_or_default(),
            amount: model.token_amount.clone().unwrap_or_default(),
            token_decimals: model.token_decimals.map(|v| v as u32),
        }),
        DbTxType::ContractCall => get_evm_tx_response::Action::ContractCall(ContractCallAction {
            to_address: model.recipient_address.clone(),
            data: model.data.clone().unwrap_or_default(),
            value_wei: model.value.clone(),
        }),
    }
}

pub struct CreateAssembleRecordParams {
    pub order_no: String,
    pub chain_id: u64,
    pub from_address: String,
    pub recipient_address: String,
    pub value: String,
    pub r#type: String,
    pub spender_address: Option<String>,
    pub token_address: Option<String>,
    pub token_amount: Option<String>,
    pub token_decimals: Option<i32>,
    pub data: Option<String>,
    pub meta: Option<String>,
    pub gas_limit: i64,
    pub max_fee_per_gas: String,
    pub max_priority_fee_per_gas: String,
    pub nonce: i64,
    pub payload_hash: String,
    pub payload: String,
    pub status: String,
    pub service: String,
}

impl Entity {
    pub async fn create_assemble_record(
        db: &DatabaseConnection,
        params: CreateAssembleRecordParams,
    ) -> Result<Model, DbErr> {
        let active_model = ActiveModel {
            id: Set(Uuid::now_v7()),
            generation: sea_orm::ActiveValue::NotSet,
            order_no: Set(params.order_no),
            status: Set(params.status),
            chain_id: Set(params.chain_id.to_string()),
            from_address: Set(Some(params.from_address)),
            recipient_address: Set(params.recipient_address),
            value: Set(params.value),
            r#type: Set(params.r#type),
            spender_address: Set(params.spender_address),
            token_address: Set(params.token_address),
            token_amount: Set(params.token_amount),
            token_decimals: Set(params.token_decimals),
            data: Set(params.data),
            meta: Set(params.meta),
            gas_limit: Set(Some(params.gas_limit)),
            max_fee_per_gas: Set(Some(params.max_fee_per_gas)),
            max_priority_fee_per_gas: Set(Some(params.max_priority_fee_per_gas)),
            nonce: Set(Some(params.nonce)),
            payload_hash: Set(Some(params.payload_hash)),
            payload: Set(Some(params.payload)),
            notify_status: Set(NotificationStatus::PENDING.to_string()),
            create_time: Set(Utc::now().into()),
            update_time: Set(Utc::now().into()),
            service: Set(Some(params.service)),
            ..Default::default()
        };
        active_model.insert(db).await
    }

    pub async fn get_by_order_no(
        db: &DatabaseConnection,
        order_no: &str,
    ) -> Result<Option<Model>, DbErr> {
        Entity::find()
            .filter(Column::OrderNo.eq(order_no))
            .one(db)
            .await
    }

    // get in-progress transaction by from_address
    pub async fn find_pending_by_from_address(
        db: &DatabaseConnection,
        from_address: &str,
    ) -> Result<Option<Model>, DbErr> {
        let terminal = [
            TransactionStatus::SUCCEEDED.as_str(),
            TransactionStatus::OFF_CHAIN_FAILED.as_str(),
            TransactionStatus::MEMPOOL_FAILED.as_str(),
            TransactionStatus::ON_CHAIN_FAILED.as_str(),
        ];
        Entity::find()
            .filter(Column::FromAddress.eq(from_address))
            .filter(Column::Status.is_not_in(terminal))
            .one(db)
            .await
    }

    // Update transaction status, optionally with signature, hash, and failure reason
    #[allow(clippy::too_many_arguments)]
    pub async fn update_status(
        db: &DatabaseConnection,
        record: Model,
        new_status: TransactionStatus,
        r: Option<String>,
        s: Option<String>,
        v: Option<i64>,
        tx_hash: Option<String>,
        revert_reason: Option<String>,
    ) -> Result<Model, sea_orm::DbErr> {
        let mut active: ActiveModel = record.into();

        if let Some(r_val) = r {
            active.signature_r = sea_orm::Set(Some(r_val));
        }
        if let Some(s_val) = s {
            active.signature_s = sea_orm::Set(Some(s_val));
        }
        if let Some(v_val) = v {
            active.signature_v = sea_orm::Set(Some(v_val));
        }
        if let Some(hash) = tx_hash {
            active.tx_hash = sea_orm::Set(Some(hash));
        }
        if let Some(reason) = revert_reason {
            active.revert_reason = sea_orm::Set(Some(reason));
        }

        active.status = sea_orm::Set(new_status.to_string());
        active.update_time = sea_orm::Set(chrono::Utc::now().into());

        active.update(db).await
    }
}
