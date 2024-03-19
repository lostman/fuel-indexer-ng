use fuel_abi_types::abi::program::{TypeApplication, TypeDeclaration};
use fuels::types::{Token, U256};

use crate::abi::ABI;
use crate::extensions::*;

pub trait Visitor {
    type Output;

    fn visit_unit(&mut self) -> Self::Output;
    fn visit_bool(&mut self, value: bool) -> Self::Output;
    fn visit_u8(&mut self, value: u8) -> Self::Output;
    fn visit_u16(&mut self, value: u16) -> Self::Output;
    fn visit_u32(&mut self, value: u32) -> Self::Output;
    fn visit_u64(&mut self, value: u64) -> Self::Output;
    fn visit_u128(&mut self, value: u128) -> Self::Output;
    fn visit_u256(&mut self, value: &U256) -> Self::Output;
    fn visit_b256(&mut self, value: &[u8; 32]) -> Self::Output;
    fn visit_struct(&mut self, name: &str, fields: &[(String, SwayValue)]) -> Self::Output;
    fn visit_enum(&mut self, variant: &str, value: &Box<SwayValue>) -> Self::Output;
    fn visit_tuple(&mut self, elems: &[SwayValue]) -> Self::Output;
    fn visit_array(&mut self, elems: &[SwayValue]) -> Self::Output;
    fn visit_vector(&mut self, elems: &[SwayValue]) -> Self::Output;
}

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

#[derive(Debug)]
pub enum BaseValue {
    Unit,
    Bool(bool),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    U128(u128),
    U256(U256),
    B256([u8; 32]),
    // RawSlice(Vec<u64>),
    // Bytes(Vec<u8>),
    // String(String),
}

#[derive(Debug)]
pub enum SwayValue {
    Base(BaseValue),
    Array(Vec<SwayValue>),
    Vector(Vec<SwayValue>),
    Struct(StructValue),
    Enum(EnumValue),
    Tuple(Vec<SwayValue>),
    Option(String, Box<SwayValue>),
    // StringSlice(StaticStringToken),
    // StringArray(StaticStringToken),
}

#[derive(Debug)]
pub struct StructValue {
    name: String,
    fields: Vec<(String, SwayValue)>,
}

#[derive(Debug)]
pub struct EnumValue {
    variant: String,
    value: Box<SwayValue>,
}

impl SwayValue {
    pub fn new(abi: &ABI, type_id: usize, token: Token) -> SwayValue {
        let type_decl = abi.types.get(&type_id).unwrap();
        match token {
            Token::Unit => SwayValue::Base(BaseValue::Unit),
            Token::Bool(x) => SwayValue::Base(BaseValue::Bool(x)),
            Token::U8(x) => SwayValue::Base(BaseValue::U8(x)),
            Token::U16(x) => SwayValue::Base(BaseValue::U16(x)),
            Token::U32(x) => SwayValue::Base(BaseValue::U32(x)),
            Token::U64(x) => SwayValue::Base(BaseValue::U64(x)),
            Token::U128(x) => SwayValue::Base(BaseValue::U128(x)),
            Token::U256(x) => SwayValue::Base(BaseValue::U256(x)),
            Token::B256(x) => SwayValue::Base(BaseValue::B256(x)),
            Token::Struct(toks) => {
                let decls: Vec<TypeDeclaration> = type_decl.decl_fields(&abi);
                let comps = type_decl.components.as_ref().unwrap();

                let mut fields = vec![];

                for (i, tok) in toks.into_iter().enumerate() {
                    let field_type_id = decls[i].type_id;
                    let field_name = comps[i].name.clone();
                    let field_value = SwayValue::new(abi, field_type_id, tok);
                    fields.push((field_name, field_value))
                }

                let name = type_decl
                    .type_field
                    .strip_prefix("struct ")
                    .unwrap()
                    .to_string();

                SwayValue::Struct(StructValue { name, fields })
            }
            Token::Enum(enum_selector) => {
                let (n, variant_token, _) = *enum_selector;
                // e.g. Transaction::Mint(Mint) => Mint
                let variant_type = type_decl.components.as_ref().unwrap()[n as usize].clone();
                let type_name = type_decl
                    .type_field
                    .strip_prefix("enum ")
                    .unwrap()
                    .to_string();
                // e.g. Option::None
                let variant = type_name + "::" + &variant_type.name;
                let value = Box::new(SwayValue::new(&abi, variant_type.type_id, variant_token));

                SwayValue::Enum(EnumValue { variant, value })
            }
            Token::Tuple(xs) => {
                let comps = type_decl.components.as_ref().unwrap();
                let mut elems = vec![];
                for (i, tok) in xs.into_iter().enumerate() {
                    let type_id = comps[i].type_id;
                    elems.push(SwayValue::new(&abi, type_id, tok))
                }
                SwayValue::Tuple(elems)
            }
            Token::Array(xs) => SwayValue::Array(Self::new_array_helper(abi, type_decl, xs)),
            Token::Vector(xs) => SwayValue::Vector(Self::new_array_helper(abi, type_decl, xs)),
            Token::StringSlice(_) => unimplemented!(),
            Token::StringArray(_) => unimplemented!(),
            Token::Bytes(_) => unimplemented!(),
            Token::String(_) => unimplemented!(),
            Token::RawSlice(_) => unimplemented!(),
        }
    }

    pub fn accept<T>(&self, visitor: &mut T) -> T::Output
    where
        T: Visitor,
    {
        match self {
            SwayValue::Base(base) => match *base {
                BaseValue::Unit => visitor.visit_unit(),
                BaseValue::Bool(value) => visitor.visit_bool(value),
                BaseValue::U8(value) => visitor.visit_u8(value),
                BaseValue::U16(value) => visitor.visit_u16(value),
                BaseValue::U32(value) => visitor.visit_u32(value),
                BaseValue::U64(value) => visitor.visit_u64(value),
                BaseValue::U128(value) => visitor.visit_u128(value),
                BaseValue::U256(value) => visitor.visit_u256(&value),
                BaseValue::B256(value) => visitor.visit_b256(&value),
            },
            SwayValue::Struct(StructValue { name, fields }) => visitor.visit_struct(&name, fields),
            SwayValue::Enum(EnumValue { variant, value }) => visitor.visit_enum(&variant, value),
            SwayValue::Tuple(values) => visitor.visit_tuple(&values),
            SwayValue::Array(values) => visitor.visit_array(&values),
            SwayValue::Vector(values) => visitor.visit_vector(&values),
            SwayValue::Option(variant, value) => visitor.visit_enum(variant, value),
        }
    }

    fn new_array_helper(abi: &ABI, type_decl: &TypeDeclaration, xs: Vec<Token>) -> Vec<SwayValue> {
        // The type of the values contained in the Array
        let elem_type = &type_decl.components.as_ref().unwrap()[0];

        // Special case for Option<T>
        let elem_decl = abi.types.get(&elem_type.type_id).unwrap();
        let elem_is_option = elem_decl.is_option();

        let mut elems = vec![];
        for tok in xs.into_iter() {
            // Special case for Option<T>
            if elem_is_option {
                // Unwrap the Option constructor. This will leave us
                // with either () for None or T for Some.
                let (n, tok, _) = tok.as_enum();

                // The type argument [0] of Option<T> is the type T
                let inner_type: &TypeApplication = &elem_type.type_arguments.as_ref().unwrap()[0];

                // Some or None
                let variant = elem_decl.components.as_ref().unwrap()[n as usize]
                    .name
                    .clone();

                elems.push(SwayValue::Option(
                    variant,
                    Box::new(SwayValue::new(&abi, inner_type.type_id, tok)),
                ))
            } else {
                elems.push(SwayValue::new(&abi, elem_type.type_id, tok))
            };
        }
        elems
    }
}

#[cfg(test)]
mod test {
    use super::*;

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
