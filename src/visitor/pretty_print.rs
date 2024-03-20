use fuels::types::U256;

use super::{SwayValue, Visitor};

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

    fn visit_struct(&mut self, struct_name: &str, fields: &[(String, SwayValue)]) -> Self::Output {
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

    fn visit_enum(&mut self, variant: &str, value: &Box<SwayValue>) -> Self::Output {
        variant.to_string() + "(" + value.accept(self).as_str() + ")"
    }

    fn visit_tuple(&mut self, elems: &[SwayValue]) -> Self::Output {
        let elem_strings: Vec<String> = elems.iter().map(|elem| elem.accept(self)).collect();
        format!("({})", elem_strings.join(", "))
    }

    fn visit_array(&mut self, elems: &[SwayValue]) -> Self::Output {
        let elem_strings: Vec<String> = elems.iter().map(|elem| elem.accept(self)).collect();
        format!("[{}]", elem_strings.join(", "))
    }

    fn visit_vector(&mut self, elems: &[SwayValue]) -> Self::Output {
        let elem_strings: Vec<String> = elems.iter().map(|elem| elem.accept(self)).collect();
        format!("[{}]", elem_strings.join(", "))
    }
}

#[cfg(test)]
mod test {
    use super::{
        super::{BaseValue, EnumValue, StructValue, SwayValue},
        *,
    };

    #[test]
    fn test() {
        let value = SwayValue::Struct(StructValue {
            name: "S".to_string(),
            fields: vec![
                ("u8_field".to_string(), SwayValue::Base(BaseValue::U8(32))),
                (
                    "arr_field".to_string(),
                    SwayValue::Array(vec![
                        SwayValue::Base(BaseValue::U8(1)),
                        SwayValue::Base(BaseValue::U8(2)),
                        SwayValue::Base(BaseValue::U8(3)),
                    ]),
                ),
                (
                    "tuple_field".to_string(),
                    SwayValue::Tuple(vec![
                        SwayValue::Base(BaseValue::U8(5)),
                        SwayValue::Base(BaseValue::U16(6)),
                        SwayValue::Base(BaseValue::U32(7)),
                        SwayValue::Base(BaseValue::Bool(true)),
                        SwayValue::Base(BaseValue::Unit),
                    ]),
                ),
                (
                    "struct_field".to_string(),
                    SwayValue::Struct(StructValue {
                        name: "T".to_string(),
                        fields: vec![],
                    }),
                ),
                (
                    "arr_struct_field".to_string(),
                    SwayValue::Array(vec![
                        SwayValue::Struct(StructValue {
                            name: "T".to_string(),
                            fields: vec![],
                        }),
                        SwayValue::Struct(StructValue {
                            name: "K".to_string(),
                            fields: vec![],
                        }),
                    ]),
                ),
                (
                    "enum_field".to_string(),
                    SwayValue::Enum(EnumValue {
                        variant: "E::A".to_string(),
                        value: Box::new(SwayValue::Base(BaseValue::Unit)), // Assuming enum A has no associated data
                    }),
                ),
            ],
        });

        let mut visitor = PrettyPrintVisitor::new();
        let result = value.accept(&mut visitor);
        let expected = "S {
    u8_field = 32,
    arr_field = [1, 2, 3],
    tuple_field = (5, 6, 7, true, ()),
    struct_field = T {
    },
    arr_struct_field = [T {
    }, K {
    }],
    enum_field = E::A(())
}";
        assert_eq!(&result, expected);
    }
}
