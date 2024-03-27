use fuel_core_client::client::pagination::{PageDirection, PaginationRequest};
use fuel_core_client::client::schema::tx::transparent_receipt::Receipt as RR;
use fuel_core_client::client::FuelClient;
use fuel_core_client_ext::{ClientExt, FullBlock, OpaqueTransaction};

use crate::types::sway::FuelBlock;
use crate::types::{Bytes32Ext, VecExt};

impl From<FullBlock> for FuelBlock {
    fn from(block: FullBlock) -> Self {
        let block_id: fuels::tx::Bytes32 = block.id.clone().into();
        let block_id = block_id.to_bits256();
        Self {
            block_id,
            height: block.header.height.clone().into(),
            header: block.header.clone().into(),
            transactions: block
                .transactions
                .iter()
                .map(Into::into)
                .collect::<Vec<crate::types::sway::Transaction>>()
                .vec_to_option_array(),
        }
    }
}

use fuel_core_types::fuel_types::canonical::Deserialize;

impl From<RR> for crate::types::sway::Receipt {
    fn from(r: RR) -> Self {
        unimplemented!("{r:#?}")
    }
}

impl From<&OpaqueTransaction> for crate::types::sway::Transaction {
    fn from(tx: &OpaqueTransaction) -> Self {
        let tx_data: crate::types::fuel::Transaction =
            crate::types::fuel::Transaction::decode(&mut tx.raw_payload.0 .0.as_slice())
                .expect("Invalid tx from client");

        let tx_extra = crate::types::TxExtra {
            id: tx.id.0 .0,
            receipts: vec![], // receipts: tx
                              //     .receipts
                              //     .as_ref()
                              //     .unwrap_or_default()
                              //     .iter()
                              //     .map(Into::into)
                              //     .collect(),
        };

        (&tx_data, tx_extra).into()
    }
}

use async_stream::stream;

pub fn block_stream(
    client: FuelClient,
    start_block: u32,
) -> impl futures::Stream<Item = FuelBlock> {
    let cursor = Some(start_block.to_string());
    let stream = futures::stream::unfold((client, cursor), |(client, cursor)| async move {
        let page_req = PaginationRequest::<String> {
            cursor: cursor.clone(),
            results: 1,
            direction: PageDirection::Forward,
        };
        match client.full_blocks(page_req).await {
            Ok(result) => Some((result.results, (client, result.cursor))),
            // HTTP or other error. Keep trying.
            Err(_) => Some((vec![], (client, cursor))),
        }
    });

    stream! {
        for await blocks in stream {
            for block in blocks {
                let block = crate::types::sway::FuelBlock {
                    block_id: block.id.0.0.to_bits256(),
                    height: block.header.height.clone().into(),
                    header: block.header.into(),
                    transactions: block.transactions.iter().map(Into::into).collect::<Vec<crate::types::sway::Transaction>>().vec_to_option_array(),
                };

                yield block
            }
        }
    }
}
