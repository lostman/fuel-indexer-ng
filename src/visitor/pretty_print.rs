use fuels::types::U256;

use super::{ParentMetadata, SwayValue, Visitor};

pub struct PrettyPrintVisitor {
    indent: usize,
}

impl PrettyPrintVisitor {
    pub fn new() -> Self {
        Self { indent: 0 }
    }
}

impl Visitor for PrettyPrintVisitor {
    type Output = String;

    fn visit_unit(&mut self) -> Self::Output {
        "()".to_string()
    }

    fn visit_bool(&mut self, value: bool) -> Self::Output {
        format!("{value}")
    }

    fn visit_u8(&mut self, value: u8) -> Self::Output {
        format!("{value}")
    }

    fn visit_u16(&mut self, value: u16) -> Self::Output {
        format!("{value}")
    }

    fn visit_u32(&mut self, value: u32) -> Self::Output {
        format!("{value}")
    }

    fn visit_u64(&mut self, value: u64) -> Self::Output {
        format!("{value}")
    }

    fn visit_u128(&mut self, value: u128) -> Self::Output {
        format!("{value}")
    }

    fn visit_u256(&mut self, value: &U256) -> Self::Output {
        hex::encode(Into::<[u8; 32]>::into(value.to_owned()))
    }

    fn visit_b256(&mut self, value: &[u8; 32]) -> Self::Output {
        hex::encode(value)
    }

    fn visit_struct(
        &mut self,
        parent_meta: &Option<ParentMetadata>,
        hash: u64,
        struct_name: &str,
        fields: &[(String, SwayValue)],
    ) -> Self::Output {
        self.indent += 4;

        // let comps = decl.components.unwrap();
        let mut result = vec![];
        for (field_name, field_value) in fields.into_iter() {
            result.push(" ".repeat(self.indent) + &field_name + " = " + &field_value.accept(self))
        }

        self.indent -= 4;

        struct_name.to_string()
            + " {\n"
            + &result.join(",\n")
            + if result.is_empty() { "" } else { "\n" }
            + &" ".repeat(self.indent)
            + "}"
    }

    fn visit_enum(
        &mut self,
        _: &Option<ParentMetadata>,
        _: u64,
        type_name: &str,
        variant: &str,
        value: &Box<SwayValue>,
    ) -> Self::Output {
        type_name.to_string() + "::" + variant + "(" + value.accept(self).as_str() + ")"
    }

    fn visit_tuple(&mut self, elems: &[SwayValue]) -> Self::Output {
        let elem_strings: Vec<String> = elems.iter().map(|elem| elem.accept(self)).collect();
        format!("({})", elem_strings.join(", "))
    }

    fn visit_array(
        &mut self,
        _: &Option<ParentMetadata>,
        _: &str,
        elems: &[SwayValue],
    ) -> Self::Output {
        let elem_strings: Vec<String> = elems.iter().map(|elem| elem.accept(self)).collect();
        format!("[{}]", elem_strings.join(", "))
    }

    fn visit_vector(&mut self, _: &str, elems: &[SwayValue]) -> Self::Output {
        let elem_strings: Vec<String> = elems.iter().map(|elem| elem.accept(self)).collect();
        format!("[{}]", elem_strings.join(", "))
    }
}

#[cfg(test)]
mod test {
    use super::{
        super::{BaseValue, SwayValue},
        *,
    };

    #[test]
    fn test() {
        fn some(value: SwayValue) -> SwayValue {
            SwayValue::Enum {
                metadata: None,
                hash: 0,
                type_name: "Option".to_string(),
                variant: "Some".to_string(),
                value: Box::new(value),
            }
        }

        let value = SwayValue::Struct {
            metadata: None,
            hash: 0u64,
            type_name: "S".to_string(),
            fields: vec![
                (
                    "u8_field".to_string(),
                    some(SwayValue::Base {
                        metadata: None,
                        value: BaseValue::U8(32),
                    }),
                ),
                (
                    "arr_field".to_string(),
                    SwayValue::Array {
                        metadata: None,
                        elem_type_name: "u8".to_string(),
                        elems: vec![
                            SwayValue::Base {
                                metadata: None,
                                value: BaseValue::U8(1),
                            },
                            SwayValue::Base {
                                metadata: None,
                                value: BaseValue::U8(2),
                            },
                            SwayValue::Base {
                                metadata: None,
                                value: BaseValue::U8(3),
                            },
                        ],
                    },
                ),
                (
                    "tuple_field".to_string(),
                    SwayValue::Tuple {
                        metadata: None,
                        elems: vec![
                            SwayValue::Base {
                                metadata: None,
                                value: BaseValue::U8(5),
                            },
                            SwayValue::Base {
                                metadata: None,
                                value: BaseValue::U16(6),
                            },
                            SwayValue::Base {
                                metadata: None,
                                value: BaseValue::U32(7),
                            },
                            SwayValue::Base {
                                metadata: None,
                                value: BaseValue::Bool(true),
                            },
                            SwayValue::Base {
                                metadata: None,
                                value: BaseValue::Unit,
                            },
                        ],
                    },
                ),
                (
                    "struct_field".to_string(),
                    SwayValue::Struct {
                        metadata: None,
                        hash: 0u64,
                        type_name: "T".to_string(),
                        fields: vec![],
                    },
                ),
                (
                    "arr_struct_field".to_string(),
                    SwayValue::Array {
                        metadata: None,
                        elem_type_name: "K".to_string(),
                        elems: vec![
                            SwayValue::Struct {
                                metadata: None,
                                hash: 0u64,
                                type_name: "K".to_string(),
                                fields: vec![(
                                    "k".to_string(),
                                    some(SwayValue::Base {
                                        metadata: None,
                                        value: BaseValue::U8(32u8),
                                    }),
                                )],
                            },
                            SwayValue::Struct {
                                metadata: None,
                                hash: 0u64,
                                type_name: "K".to_string(),
                                fields: vec![(
                                    "k".to_string(),
                                    some(SwayValue::Base {
                                        metadata: None,
                                        value: BaseValue::U8(0u8),
                                    }),
                                )],
                            },
                        ],
                    },
                ),
                (
                    "enum_field".to_string(),
                    SwayValue::Enum {
                        metadata: None,
                        hash: 0,
                        type_name: "E".to_string(),
                        variant: "A".to_string(),
                        value: Box::new(SwayValue::Base {
                            metadata: None,
                            value: BaseValue::Unit,
                        }),
                    },
                ),
            ],
        };

        let mut visitor = PrettyPrintVisitor::new();
        let result = value.accept(&mut visitor);
        let expected = "S {
    u8_field = Option::Some(32),
    arr_field = [1, 2, 3],
    tuple_field = (5, 6, 7, true, ()),
    struct_field = T {
    },
    arr_struct_field = [K {
        k = Option::Some(32)
    }, K {
        k = Option::Some(0)
    }],
    enum_field = E::A(())
}";
        assert_eq!(&result, expected);

        //         value.flatten_option();

        //         let result = value.accept(&mut visitor);
        //         let expected = "S {
        //     u8_field = 32,
        //     arr_field = [1, 2, 3],
        //     tuple_field = (5, 6, 7, true, ()),
        //     struct_field = T {
        //     },
        //     arr_struct_field = [K {
        //         k = 32
        //     }, K {
        //         k = 0
        //     }],
        //     enum_field = E::A(())
        // }";
        //         assert_eq!(&result, expected);
    }
}
