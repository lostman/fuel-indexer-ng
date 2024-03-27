use fuel_asm::RegId;
use fuel_vm::{
    error::{PanicOrBug, SimpleResult},
    prelude::{Interpreter, MemoryRange, PanicReason},
};
use fuels::core::codec::ABIDecoder;
use fuels::types::Token;

use std::collections::HashSet;

use crate::extensions::*;
use crate::visitor::{db_save, SwayValue};

pub fn save<S, Tx>(vm: &mut Interpreter<S, Tx, super::MyEcal>, rb: RegId) -> SimpleResult<()> {
    let start = std::time::Instant::now();

    #[cfg(debug_assertions)]
    println!(">> ECAL::save()");
    let (type_id, addr, size): (u64, u64, u64) = {
        let addr = vm.registers()[rb];
        let r = MemoryRange::new(addr, 3 * 8)?;
        let bytes: [u8; 3 * 8] = vm.memory()[r.usizes()].try_into().unwrap();
        fuels::core::codec::try_from_bytes(&bytes, super::DECODER_CONFIG).unwrap()
    };
    let type_id = type_id as usize;

    let data = {
        let r = MemoryRange::new(addr, size)?;
        let mut bytes = Vec::with_capacity(size as usize);
        bytes.extend_from_slice(&vm.memory()[r.usizes()]);
        bytes
    };

    let param_type = vm.ecal_state_mut().abi.param_type(type_id);
    let tokens = ABIDecoder::new(super::DECODER_CONFIG)
        .decode(&param_type, data.as_ref())
        .unwrap();

    let mut value = SwayValue::new(&vm.ecal_state().abi, type_id as usize, tokens);

    #[cfg(debug_assertions)]
    println!("VALUE WO Meta: {value:?}");

    value.flatten_option();
    let value = value.with_metadata(None);

    //value.add_metadata();
    #[cfg(debug_assertions)]
    println!("VALUE W Meta: {value:?}");
    use crate::visitor::db_save::Value;
    let generate_start = std::time::Instant::now();
    let mut visitor = db_save::SaveStmtBuilder::new();
    match value.accept(&mut visitor) {
        Value::Id(_) => {
            let new_stmt = visitor.build_stmt();
            #[cfg(debug_assertions)]
            println!(">> NEW SAVE STMT: {new_stmt}");
            let generate_duration = generate_start.elapsed();
            let exec_start = std::time::Instant::now();
            let rows_affected = futures::executor::block_on(
                sqlx::query(&new_stmt).execute(&vm.ecal_state().db_pool),
            )
            .unwrap()
            .rows_affected();
            let exec_duration = exec_start.elapsed();

            let duration = start.elapsed();

            println!("ECAL::save: {duration:?}, stmt gen: {generate_duration:?}, stmt exec: {exec_duration:?}, rows affected {rows_affected}");

            Ok(())
        }
        _ => Err(PanicOrBug::Panic(PanicReason::EcalError)),
    }
}

// The structure of the generated statement:
//
// WITH
//  {struct_name}_new_row_{hash} AS (
//     INSERT INTO {struct_name} (
//         {field_name_1}, {field_name_2}, ...
//     ) (
//         SELECT
//         {value_1}, {value_2}, ...
//         WHERE {equality_test}
//     )
// )
//
// Example:
//
// WITH
//   Header_new_row_9912053318927343077 AS (
//     INSERT INTO "Header" (
//       "block_id", "da_height", "transactions_count",
//       "message_receipt_count", "transactions_root",
//       "message_receipt_root", "height",
//       "prev_root"
//     ) (
//       SELECT
//         '22ef24550807414b8a34ceee9a587cc51bfc32b081bcc4c86bea1b64763ff0f5',
//         5401269,
//         1,
//         0,
//         'bba903a8055d326c44f6a193545789d5ba77c6325990df7635ed483170667e84',
//         'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
//         6026008,
//         '3faf85d7f3e373e740ad2ba5f599e4542002ae5635b3e132c8ebac011e8ecc69'
//       WHERE
//         NOT EXISTS (
//           SELECT
//             1
//           FROM
//             "Header"
//           WHERE
//             "block_id" = '22ef24550807414b8a34ceee9a587cc51bfc32b081bcc4c86bea1b64763ff0f5'
//             AND "da_height" = 5401269
//             AND "transactions_count" = 1
//             AND "message_receipt_count" = 0
//             AND "transactions_root" = 'bba903a8055d326c44f6a193545789d5ba77c6325990df7635ed483170667e84'
//             AND "message_receipt_root" = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
//             AND "height" = 6026008
//             AND "prev_root" = '3faf85d7f3e373e740ad2ba5f599e4542002ae5635b3e132c8ebac011e8ecc69'
//         )
//     ) RETURNING id
//   ),
