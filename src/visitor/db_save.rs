use case::CaseExt;

use std::{
    collections::{HashMap, HashSet, VecDeque},
    ops::Deref,
};

use super::{ParentMetadata, SwayValue, Visitor};

pub struct SaveStmtBuilder {
    unique_stmts: HashSet<String>,
    stmts: Vec<String>,
    array_insert_stmts: VecDeque<String>,
    enum_assoc_stmts: VecDeque<String>,
}

impl SaveStmtBuilder {
    pub fn new() -> Self {
        Self {
            stmts: vec![],
            array_insert_stmts: VecDeque::new(),
            enum_assoc_stmts: VecDeque::new(),
            unique_stmts: HashSet::new(),
        }
    }

    pub fn build_stmt(&mut self) -> String {
        self.stmts.extend(self.build_array_inserts());
        self.stmts.extend(self.build_enum_assoc_inserts());
        let stmts = self.stmts.join(", ");
        // This will not return any rows, but it's a valid SQL statement.
        let noop = "SELECT 1 WHERE FALSE".to_string();

        // A valid SQL statement must follow the WITH clause. It is either an
        // empty statemnts, or a statement inserting the array elements if the
        // array is not empty.
        // let insert_stmt = if self.array_insert_stmts.is_empty() {
        //     noop
        // } else {
        //     self.build_array_inserts(binding_name)
        // };

        format!("WITH {stmts} {noop}",)
    }

    fn build_array_inserts(&self) -> Vec<String> {
        // let binding_name_short: String =
        //     format!("{}_id", binding_name_full.split("_id_").nth(0).unwrap());
        let inserts = self
            .array_insert_stmts
            .clone()
            .into_iter()
            // .map(|s| s.replace(&binding_name_short, &binding_name_full))
            .collect::<Vec<String>>();

        let mut xs = vec![];
        for (i, insert) in inserts.iter().enumerate() {
            xs.push(format!("ArrInsert_{i} AS ({insert})"))
        }
        xs
    }

    fn build_enum_assoc_inserts(&self) -> Vec<String> {
        let inserts = self
            .enum_assoc_stmts
            .clone()
            .into_iter()
            // .map(|s| s.replace(&binding_name_short, &binding_name_full))
            .collect::<Vec<String>>();

        let mut xs = vec![];
        for (i, insert) in inserts.iter().enumerate() {
            xs.push(format!("EnumAssoc_{i} AS ({insert})"))
        }
        xs
    }

    fn push_stmt(&mut self, s: String) {
        if self.unique_stmts.insert(s.clone()) {
            self.stmts.push(s);
        }
    }
}

#[derive(Debug, Clone)]
pub enum Value {
    // Base value, e.g., 1, "()", "false"
    Base(String),
    // ID of a value from another table
    Id(String),
    // Returned after visiting an array or a vector
    None,
}

impl Visitor for SaveStmtBuilder {
    type Output = Value;

    fn visit_unit(&mut self) -> Self::Output {
        Value::None
    }

    fn visit_bool(&mut self, value: bool) -> Self::Output {
        Value::Base(format!("{value}"))
    }

    fn visit_u8(&mut self, value: u8) -> Self::Output {
        Value::Base(format!("{value}"))
    }

    fn visit_u16(&mut self, value: u16) -> Self::Output {
        Value::Base(format!("{value}"))
    }

    fn visit_u32(&mut self, value: u32) -> Self::Output {
        Value::Base(format!("{value}"))
    }

    fn visit_u64(&mut self, value: u64) -> Self::Output {
        Value::Base(format!("{value}"))
    }

    fn visit_u128(&mut self, value: u128) -> Self::Output {
        Value::Base(format!("{value}"))
    }

    fn visit_u256(&mut self, value: &fuels::types::U256) -> Self::Output {
        Value::Base(format!("{value}"))
    }

    fn visit_b256(&mut self, value: &[u8; 32]) -> Self::Output {
        Value::Base(format!("\'{}\'", hex::encode(value)))
    }

    fn visit_struct(
        &mut self,
        parent_meta: Option<ParentMetadata>,
        hash: u64,
        name: &str,
        fields: &[(String, SwayValue)],
    ) -> Self::Output {
        let mut columns: Vec<String> = vec![];
        let mut selects: Vec<String> = vec![];
        let mut sources: Vec<String> = vec![];
        let mut wheres: Vec<String> = vec![];
        for (field_name, field_value) in fields {
            match field_value.accept(self) {
                Value::Id(id_binding) => {
                    columns.push(format!("\"{}Id\"", field_name));
                    wheres.push(format!(
                        "\"{field_name}Id\" = (SELECT id FROM {id_binding})"
                    ));
                    selects.push(format!("{id_binding}.id AS {field_name}Id"));
                    if !sources.contains(&id_binding) {
                        sources.push(id_binding);
                    }
                }
                Value::Base(value) => {
                    columns.push(format!("\"{}\"", field_name));
                    wheres.push(format!("\"{field_name}\" = {value}"));
                    selects.push(value);
                }
                Value::None => (),
            }
        }

        let selects = selects.join(", ");

        let columns = if columns.is_empty() {
            "".to_string()
        } else {
            format!("({})", columns.join(", "))
        };

        let sources = if sources.is_empty() {
            "".to_string()
        } else {
            format!("FROM {}", sources.join(", "))
        };

        let wheres = if wheres.is_empty() {
            "".to_string()
        } else {
            format!("WHERE {}", wheres.join(" AND "))
        };

        // let hash = parent_meta.as_ref().map(|x| x.parent_hash).unwrap_or(0);

        let hash = {
            let mut hasher = std::hash::DefaultHasher::new();
            let value = SwayValue::Struct(None, name.to_string(), fields.to_vec());
            value.hash(&mut hasher);
            std::hash::Hasher::finish(&hasher)
        };

        let hash = fields
            .iter()
            .next()
            .iter()
            .filter_map(|(_, v)| v.metadata().as_ref())
            .map(|m| m.parent_hash)
            .next()
            // For structs with no fields
            .unwrap_or(0u64);
        //.expect(&format!("{name} {parent_meta:#?}"));

        // TODO
        // let hash = {
        //     let hash: &mut usize = self.ids.entry(name.to_string()).or_insert(0);
        //     *hash += 1;
        //     *hash
        // };

        let stmt1 = format!(
            "{name}_new_row_struct_{hash} AS
                (INSERT INTO \"{name}\" {columns}
                    (SELECT {selects} {sources} WHERE NOT EXISTS
                        (SELECT 1 FROM \"{name}\" {wheres})) RETURNING id)"
        );
        self.push_stmt(stmt1);

        let stmt2 = format!(
            "{name}_id_{hash} AS
                (SELECT id from {name}_new_row_struct_{hash}
                    UNION ALL
                SELECT id from \"{name}\" {wheres} LIMIT 1)"
        );
        self.push_stmt(stmt2);

        let binding_id = format!("{name}_id_{hash}");

        Value::Id(binding_id)
    }

    // e.g. saving:
    // struct Script { outputs: [Option<Output>; 7] }

    // 1. Save struct associated with enum's variant (i.e.) the enum's inner value
    // INSERT INTO "OutputCoin" ({fields}) SELECT ({values}) RETURNING id

    // 2. Save the enum itself
    // INSERT INTO "Output" ("CoinId") VALUES (SELECT id FROM OutputCoin_id_{hash}) RETURNING id

    // 3. Save the association to Outputs
    // INSERT INTO "Outputs" ("ScriptId", "OutputId")
    //   (SELECT id FROM Script_id as "ScriptId", SELECT id FROM Output_id_{hash} as "OutputId")

    fn visit_enum(
        &mut self,
        parent_meta: Option<ParentMetadata>,
        type_name: &str,
        variant: &str,
        enum_inner_value: &Box<SwayValue>,
    ) -> Self::Output {
        #[cfg(debug_assertions)]
        println!("VISIT ENUM: type_name {type_name}, variant {variant}, meta {parent_meta:#?}");
        let inner_result = enum_inner_value.accept(self);
        // For saving values in the database, we can step through Option. If the
        // value is Option::None, the result is Value::None which indicates that
        // after visiting this value, there is nothing that needs to be included
        // in the subsequent statement. If the value is Option::Some(x), then
        // the result is simply that of
        if type_name == "Option" {
            return inner_result;
        }
        // e.g. 1) OutputCoin
        match inner_result {
            Value::Id(value_binding) => {
                let enum_inner_value_hash = {
                    match enum_inner_value.deref() {
                        SwayValue::Struct(_, hash, _, _) => hash,
                        _ => panic!(""),
                    }
                };
                // let enum_inner_value_hash = {
                //     let mut hasher = std::hash::DefaultHasher::new();
                //     enum_inner_value.hash(&mut hasher);
                //     std::hash::Hasher::finish(&hasher)
                // };
                // let parent = parent_meta
                //     .as_ref()
                //     .map(|x| x.parent_type.clone())
                //     .unwrap_or("ZZZ".to_string());

                // e.g. Transaction::Mint => Mint
                let column_name = variant
                    .split("::")
                    .nth(1)
                    .expect(&format!("{type_name} and {variant}"))
                    .to_string();
                // Step 1:
                // e.g. INSERT INTO "Transaction" ("MintId") VALUES
                //          ((SELECT id FROM Mint_id_{hash} AS "MintId"))
                // e.g. Input_new_row_enum_{hash} AS
                //          INSERT INTO "Input" ("CoinSignedId") VALUES
                //              ((SELECT id FROM CoinSigned_id_{hash} AS "CoinSignedId"))
                let stmt = format!(
                    "{type_name}_new_row_enum_{enum_inner_value_hash} AS
                        (INSERT INTO \"{type_name}\" (\"{column_name}Id\")
                        VALUES
                        ((SELECT id FROM {value_binding} AS \"{column_name}Id\"))
                        RETURNING id)"
                );
                self.push_stmt(stmt.clone());

                // Step 2: We can get the ID of the value inserted in Step 1
                // from here:
                // e.g. Input_id_{hash} AS
                //          (SELECT id ... UNION ALL SELECT id ...)
                let id_binding_name = format!("{type_name}_id_{enum_inner_value_hash}");
                // TODO
                let wheres = "".to_string();

                let stmt2 = format!(
                    "{id_binding_name} AS
                        (SELECT id from {type_name}_new_row_enum_{enum_inner_value_hash}
                            UNION ALL
                        SELECT id from \"{type_name}\" {wheres} LIMIT 1)"
                );
                self.push_stmt(stmt2.clone());

                let def = ParentMetadata {
                    parent_field: "inputs".to_string(),
                    parent_hash: 1234u64,
                    parent_type: "Script".to_string(),
                };

                let table_name = &parent_meta
                    .as_ref()
                    .unwrap_or(&def)
                    .parent_field
                    .to_capitalized();
                let parent_type = &parent_meta.as_ref().unwrap_or(&def).parent_type;
                let parent_hash = &parent_meta.as_ref().unwrap_or(&def).parent_hash;

                // Example:
                // FuelBlock
                //   [Option<Transaction>] =unwrap_option=> [Transaction]
                //     enum Transaction::Create
                //       struct Create
                //         inputs: [Option<Input>] =unwrap_option=> [Input]
                //           enum Input::CoinSigned(Coin)

                // So,
                // 1. SAVE "struct Coin" into table "Coin" as Coin_new_row_{hash} (visit_struct)
                // 2. GET Coin_id_{hash}
                // 3. SAVE the **enum** association between "struct Coin" and "Input::CoinSigned" in table "Input" (visit_enum.stmt)
                // 4. GET Input_id_{hash}
                // 5. SAVE the **array** association between the Input_id_{hash} and it's parent type
                //        INSERT INTO "Inputs" ("ScriptId", "InputId")

                // Script { inputs: Vec<Input> } or Create { inputs: Vec<Input> }
                //
                // TODO: Both Script and Create have `inputs` field. Change
                // schema generator to name the tables ScriptInputs and
                // CoinInputs accordingly.
                //
                // e.g. INSERT INTO "ScriptInputs" ("ScriptId", "InputId") VALUES
                //         ((SELECT id FROM Script_id_{hash} as "ScriptId"),
                //          (SELECT id FROM Input_id_{hash} as "InputId"))
                let stmt3 = format!(
                    "INSERT INTO \"{table_name}\" (\"{parent_type}Id\", \"{type_name}Id\") VALUES
                        ((SELECT id from {parent_type}_id_{parent_hash} AS \"{parent_type}Id\"),
                         (SELECT id from {id_binding_name} AS \"{type_name}Id\"))"
                );
                #[cfg(debug_assertions)]
                println!("{stmt}\n{stmt2}\n{stmt3}\n");
                // if table_name.as_str() == "Inputs" && parent_type == "Create" {
                //     panic!()
                // }
                // Enums are like one element arrays. So an enum INSERT statemnt
                // is the same as array's, except with a single value.
                // self.enum_assoc_stmts.push_back(stmt3);

                //panic!("binding_name {binding_name}, type_name {type_name}, meta {parent_meta:#?}, stmt {stmt3}");

                // // Process array inserts, if any
                // let inserts: Vec<String> = self.array_insert_stmts.pop_front().unwrap_or(vec![]);
                // let mut result = vec![];
                // for fragment in inserts {
                //     result.push(format!("(({binding_name}{fragment}"))
                // }
                // if !result.is_empty() {
                //     let result = result.join(", ");
                //     panic!("{result}");
                // }

                // return the binding name
                Value::Id(id_binding_name)
            }
            Value::None => Value::None,
            // Value::Base(b) if b == "()" => Value::Base(b.to_string()),
            Value::Base(b) => {
                panic!("value {b}, variant {variant}, type_name {type_name} {parent_meta:#?}")
            }
        }
    }

    fn visit_tuple(&mut self, elems: &[SwayValue]) -> Self::Output {
        for e in elems {
            e.accept(self);
        }
        Value::None
    }

    fn visit_array(
        &mut self,
        parent_meta: Option<ParentMetadata>,
        elem_type: &str,
        elems: &[SwayValue],
    ) -> Self::Output {
        if elem_type == "u8" {
            // TODO
            return Value::None;
        }

        // Visit array elements, gather results.
        let mut values = vec![];
        for e in elems {
            values.push(e.accept(self));
        }

        // When saving [Option<T>; N], e.g. [Option<Transaction>; N], we need to
        // know the Option's inner type.
        let mut elem_type = elem_type.to_string();
        if elem_type == "Option" {
            if let Some(elem) = elems.first() {
                elem_type = match elem {
                    SwayValue::Enum(_, type_name, _, _) => type_name.clone(),
                    SwayValue::Struct(_, _, type_name, _) => type_name.clone(),
                    _ => panic!(
                        "Array [Option<T>; N] is only supported when T is an enum or a struct."
                    ),
                };
            } else {
                return Value::None;
            }
        };

        // And if the array has a parent field, generate a statment that
        // associates the newly inserted array values with that parent field.
        if let Some(parent_meta) = parent_meta {
            let table_name = parent_meta.parent_field.to_capitalized();
            let parent_type = &parent_meta.parent_type;
            let parent_hash = &parent_meta.parent_hash;

            let mut values = vec![];
            for e in elems {
                match e.accept(self) {
                    Value::None => (),
                    // e.g. Mint_id_{hash}, Input_id_{hash}, ...
                    Value::Id(id) => values.push(format!(
                        "((SELECT id from {parent_type}_id_{parent_hash} AS \"{parent_type}Id\"),
                              (SELECT id from {id} AS \"{elem_type}Id\"))"
                    )),
                    // e.g. 0u8, 0u256, true, ...
                    Value::Base(x) => values.push(format!(
                        "((SELECT id from {parent_type}_id_{parent_hash} AS \"{parent_type}Id\"),
                          (SELECT {x} AS \"{elem_type}\"))"
                    )),
                }
            }

            if !values.is_empty() {
                let values = values.join(", ");
                let stmt = format!(
                    "INSERT INTO \"{table_name}\"
                        (\"{parent_type}Id\", \"{elem_type}Id\") VALUES {values}"
                );
                self.array_insert_stmts.push_back(stmt);
            }
        };

        // if let Some(parent_meta) = parent_meta {

        //     let values = vec![]
        //     for value in results {
        //         let stmt3 = format!(
        //             "INSERT INTO \"{table_name}\" (\"{parent_type}Id\", \"{elem_type}Id\") VALUES
        //                 ((SELECT id from {parent_type}_id_{parent_hash} AS \"{parent_type}Id\"),
        //                  (SELECT id from {id_binding_name} AS \"{elem_type}Id\"))"
        //         );
        //     }
        // }

        Value::None
        //     // Generate an array insert statement using the results from above
        //     INSERT INTO "Transactions" ("FuelBlockId", TransactionId") VALUES ...
        // }
    }

    fn visit_vector(&mut self, elem_type: &str, elems: &[SwayValue]) -> Self::Output {
        let mut result: Vec<String> = vec![];
        for e in elems {
            match e.accept(self) {
                Value::Id(id_binding) => result.push(id_binding),
                x => panic!("Expected an ID for each value fom the array that was inserted into the database, but got {x:#?}")
            }
        }
        Value::None
    }
}
