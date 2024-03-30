use std::hash::Hash;

use fuel_abi_types::abi::program::{TypeApplication, TypeDeclaration};
use fuels::types::{Token, U256};

use crate::abi::ABI;
use crate::extensions::*;

pub mod db_save;
pub mod pretty_print;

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
    fn visit_struct(
        &mut self,
        parent_meta: Option<ParentMetadata>,
        hash: u64,
        name: &str,
        fields: &[(String, SwayValue)],
    ) -> Self::Output;
    fn visit_enum(
        &mut self,
        parent_meta: Option<ParentMetadata>,
        type_name: &str,
        variant: &str,
        value: &Box<SwayValue>,
    ) -> Self::Output;
    fn visit_tuple(&mut self, elems: &[SwayValue]) -> Self::Output;
    fn visit_array(
        &mut self,
        parent_meta: Option<ParentMetadata>,
        type_name: &str,
        elems: &[SwayValue],
    ) -> Self::Output;
    fn visit_vector(&mut self, type_name: &str, elems: &[SwayValue]) -> Self::Output;
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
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

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct ParentMetadata {
    pub parent_hash: u64,
    // e.g. for `t: T` where `struct S { values: [T] }` the parent field would be `values`
    pub parent_field: String,
    // for the example above, the parent type would be `S`
    pub parent_type: String,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum SwayValue {
    Base(Option<ParentMetadata>, BaseValue),
    // (Parent Field (Name, Type), Type, Elements)
    Array(Option<ParentMetadata>, String, Vec<SwayValue>),
    // (Type, Elements)
    Vector(Option<ParentMetadata>, String, Vec<SwayValue>),
    // (Name, Fields), e.g. ("S", vec![])
    Struct(
        Option<ParentMetadata>,
        u64,
        String,
        Vec<(String, SwayValue)>,
    ),
    // (Type, Variant, Value), e.g. ("Option", "Some", SwayValue::U8(0u8))
    Enum(Option<ParentMetadata>, String, String, Box<SwayValue>),
    Tuple(Option<ParentMetadata>, Vec<SwayValue>),
    // StringSlice(StaticStringToken),
    // StringArray(StaticStringToken),
}

impl SwayValue {
    pub fn metadata(&self) -> &Option<ParentMetadata> {
        match self {
            SwayValue::Base(meta, _) => meta,
            SwayValue::Array(meta, _, _) => meta,
            SwayValue::Vector(meta, _, _) => meta,
            SwayValue::Struct(meta, _, _, _) => meta,
            SwayValue::Enum(meta, _, _, _) => meta,
            SwayValue::Tuple(meta, _) => meta,
        }
    }

    pub fn with_metadata(self, parent_meta: Option<ParentMetadata>) -> SwayValue {
        let hash = {
            let mut hasher = std::hash::DefaultHasher::new();
            self.hash(&mut hasher);
            std::hash::Hasher::finish(&hasher)
        };
        match self {
            SwayValue::Base(None, value) => SwayValue::Base(parent_meta, value),
            SwayValue::Array(None, type_name, elems) => {
                assert!(parent_meta.is_some());
                let elems = elems
                    .into_iter()
                    .map(|value| value.with_metadata(parent_meta.clone()))
                    .collect();
                SwayValue::Array(parent_meta, type_name, elems)
            }
            SwayValue::Vector(None, type_name, elems) => {
                assert!(parent_meta.is_some());
                let elems = elems
                    .into_iter()
                    .map(|value| value.with_metadata(parent_meta.clone()))
                    .collect();
                SwayValue::Vector(parent_meta, type_name, elems)
            }
            SwayValue::Tuple(None, elems) => {
                assert!(parent_meta.is_some());
                let elems = elems
                    .into_iter()
                    .map(|value| value.with_metadata(parent_meta.clone()))
                    .collect();
                SwayValue::Tuple(parent_meta, elems)
            }
            SwayValue::Struct(None, 0u64, type_name, fields) => {
                let mut with_meta: Vec<(String, SwayValue)> = vec![];
                for (field_name, field_value) in fields {
                    let meta = ParentMetadata {
                        parent_field: field_name.clone(),
                        parent_type: type_name.clone(),
                        parent_hash: hash,
                    };
                    with_meta.push((field_name.clone(), field_value.with_metadata(Some(meta))))
                }
                SwayValue::Struct(parent_meta, hash, type_name, with_meta)
            }
            SwayValue::Enum(None, type_name, variant, inner_value) => {
                let inner_value = inner_value.with_metadata(parent_meta.clone());
                SwayValue::Enum(parent_meta, type_name, variant, Box::new(inner_value))
            }
            x => panic!("Can only add metadata to a value which dosn't have any. Got: {x:#?}"),
        }
    }

    /// Flattens `Option` values within this `SwayValue`, removing the `Option` layer.
    pub fn flatten_option(&mut self) {
        let mut stack = vec![self];

        while let Some(current) = stack.pop() {
            match current {
                SwayValue::Enum(_, type_name, _, box_value) if type_name.ends_with("Option") => {
                    // Replace `Option` with its contained value.
                    *current = *box_value.clone();
                    stack.push(current);
                }
                SwayValue::Enum(_, _, _, box_value) => {
                    stack.push(box_value);
                }
                SwayValue::Struct(_, _, _, fields) => {
                    for (_, field_value) in fields.iter_mut() {
                        stack.push(field_value);
                    }
                }
                SwayValue::Array(_, _, values) | SwayValue::Vector(_, _, values) => {
                    for value in values.iter_mut() {
                        stack.push(value);
                    }
                }
                SwayValue::Tuple(_, values) => {
                    for value in values.iter_mut() {
                        stack.push(value);
                    }
                }
                // For other cases, we don't do anything.
                _ => (),
            }
        }
    }

    pub fn new(abi: &ABI, type_id: usize, token: Token) -> SwayValue {
        let type_decl = abi.types.get(&type_id).unwrap();
        match token {
            Token::Unit => SwayValue::Base(None, BaseValue::Unit),
            Token::Bool(x) => SwayValue::Base(None, BaseValue::Bool(x)),
            Token::U8(x) => SwayValue::Base(None, BaseValue::U8(x)),
            Token::U16(x) => SwayValue::Base(None, BaseValue::U16(x)),
            Token::U32(x) => SwayValue::Base(None, BaseValue::U32(x)),
            Token::U64(x) => SwayValue::Base(None, BaseValue::U64(x)),
            Token::U128(x) => SwayValue::Base(None, BaseValue::U128(x)),
            Token::U256(x) => SwayValue::Base(None, BaseValue::U256(x)),
            Token::B256(x) => SwayValue::Base(None, BaseValue::B256(x)),
            Token::Struct(toks) => {
                let decls: Vec<TypeDeclaration> = type_decl.decl_fields(&abi);
                let comps = type_decl.components.as_ref().unwrap();

                let name = type_decl
                    .type_field
                    .strip_prefix("struct ")
                    .unwrap()
                    .to_string();

                let mut fields = vec![];

                for (i, token) in toks.into_iter().enumerate() {
                    let field_type_id = decls[i].type_id;
                    let field_name = comps[i].name.clone();
                    let field_value = SwayValue::new(abi, field_type_id, token);
                    fields.push((field_name, field_value))
                }

                SwayValue::Struct(None, 0, name, fields.clone())
            }
            Token::Enum(enum_selector) => {
                let (n, variant_token, _) = *enum_selector;
                // e.g. Transaction::Mint(Mint) => Mint
                #[cfg(debug_assertions)]
                println!("{type_decl:?}");
                let variant_type = type_decl
                    .components
                    .as_ref()
                    .expect(&format!("{type_decl:?}"))[n as usize]
                    .clone();
                let type_name = type_decl
                    .type_field
                    .strip_prefix("enum ")
                    .expect(&format!("{variant_type:?} {type_decl:?}"))
                    .to_string();
                // e.g. Transaction::Mint, Option::None
                let variant = type_name.clone() + "::" + &variant_type.name;
                let value = SwayValue::new(&abi, variant_type.type_id, variant_token);

                SwayValue::Enum(None, type_name, variant, Box::new(value))
            }
            Token::Tuple(xs) => {
                let comps = type_decl.components.as_ref().unwrap();
                let mut elems = vec![];
                for (i, tok) in xs.into_iter().enumerate() {
                    let type_id = comps[i].type_id;
                    elems.push(SwayValue::new(&abi, type_id, tok))
                }
                SwayValue::Tuple(None, elems)
            }
            Token::Array(xs) => {
                let (elem_type_name, elems) = Self::new_array_helper(abi, type_decl, xs);
                #[cfg(debug_assertions)]
                println!("ARRAY {elem_type_name} {type_decl:?}");
                // let elems: Vec<SwayValue> = xs
                //     .into_iter()
                //     .map(|t| SwayValue::new(abi, elem_type_id, t))
                //     .collect();
                SwayValue::Array(None, elem_type_name.to_string(), elems)
            }
            Token::Vector(xs) => {
                let (elem_type_name, elems) = Self::new_array_helper(abi, type_decl, xs);
                SwayValue::Vector(None, elem_type_name, elems)
            }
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
            SwayValue::Base(_, base) => match *base {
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
            SwayValue::Struct(parent_meta, hash, name, fields) => {
                visitor.visit_struct(parent_meta.clone(), *hash, &name, fields)
            }
            SwayValue::Enum(parent_meta, type_name, variant, value) => {
                visitor.visit_enum(parent_meta.clone(), &type_name, &variant, value)
            }
            SwayValue::Tuple(parent_meta, values) => visitor.visit_tuple(&values),
            SwayValue::Array(parent_meta, type_name, values) => {
                visitor.visit_array(parent_meta.clone(), type_name, values)
            }
            SwayValue::Vector(parent_meta, type_name, values) => {
                visitor.visit_vector(type_name, &values)
            }
        }
    }

    fn new_array_helper(
        abi: &ABI,
        type_decl: &TypeDeclaration,
        xs: Vec<Token>,
    ) -> (String, Vec<SwayValue>) {
        // The type of the values contained in the Array
        let elem_type = &type_decl.components.as_ref().unwrap()[0];
        assert_eq!(
            elem_type.name, "__array_element",
            "Expected an array TypeApplication but got {elem_type:?}"
        );
        let elem_decl = abi.types.get(&elem_type.type_id).unwrap();

        let mut elems = vec![];
        let mut elem_type_name = "".to_string();
        for tok in xs.into_iter() {
            // Special case for Option<T>
            if elem_decl.is_option() {
                // Unwrap the Option constructor. This will leave us
                // with either () value for None or T value for Some.
                let (n, tok, _) = tok.as_enum();

                // The type argument [0] of Option<T> is the type T
                let inner_type: &TypeApplication = &elem_type.type_arguments.as_ref().unwrap()[0];

                // Some or None
                let variant = elem_decl.components.as_ref().unwrap()[n as usize]
                    .name
                    .clone();

                elems.push(SwayValue::Enum(
                    None,
                    "Option".to_string(),
                    variant,
                    Box::new(SwayValue::new(&abi, inner_type.type_id, tok)),
                ));
                let inner_decl = abi.types.get(&inner_type.type_id).unwrap();
                elem_type_name = inner_decl
                    .type_field
                    .strip_prefix("enum ")
                    .or(inner_decl.type_field.strip_prefix("struct "))
                    .unwrap_or(&inner_decl.type_field)
                    .to_string();
                // elem_type_name = elem_decl.type_field.clone();
            } else {
                elems.push(SwayValue::new(&abi, elem_type.type_id, tok));
                elem_type_name = elem_decl
                    .type_field
                    .strip_prefix("enum ")
                    .or(elem_decl.type_field.strip_prefix("struct "))
                    .unwrap_or(&elem_decl.type_field)
                    .to_string();
            };
        }
        (elem_type_name, elems)
    }
}
