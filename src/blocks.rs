use fuel_core_client::client::pagination::{PageDirection, PaginationRequest};
use fuel_core_client::client::schema::schema::__fields::Query::_memory_arguments::start;
use fuel_core_client::client::schema::tx::transparent_receipt::Receipt as RR;
use fuel_core_client::client::FuelClient;
use fuel_core_client_ext::{ClientExt, FullBlock, OpaqueTransaction};
use fuels::core::{codec::ABIEncoder, traits::Tokenizable};

use crate::types::sway;
use crate::types::sway::FuelBlock;
use crate::types::{Bytes32Ext, VecExt};

use async_stream::stream;

pub fn encoded_block_stream(
    client: FuelClient,
    start_block: u32,
) -> impl futures::Stream<Item = Vec<u8>> {
    let stream = block_stream(client, start_block);
    stream! {
        for await block in stream {
            yield ABIEncoder::encode(&[block.into_token()])
            .unwrap()
            .resolve(0);
        }
    }
}

pub fn block_stream(
    client: FuelClient,
    start_block: u32,
) -> impl futures::Stream<Item = FuelBlock> {
    let cursor = Some(start_block.to_string());
    let stream = futures::stream::unfold((client, cursor), |(client, cursor)| async move {
        let page_req = PaginationRequest::<String> {
            cursor: cursor.clone(),
            results: 64,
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
                let transactions: Vec<sway::Transaction> = block.transactions
                        .into_iter()
                        .map(Into::into)
                        .collect();
                let block = sway::FuelBlock {
                    block_id: block.id.0.0.to_bits256(),
                    height: block.header.height.clone().into(),
                    header: block.header.into(),
                    transactions: transactions.vec_to_option_array(),
                };

                yield block
            }
        }
    }
}
