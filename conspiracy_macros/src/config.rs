use proc_macro::TokenStream as LegacyTokenStream;
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{
    Attribute, Expr, Field, FieldMutability, Ident, Token, Type, Visibility, braced, parenthesized,
    parse::{Parse, ParseStream},
    parse_macro_input, parse_quote,
    punctuated::Punctuated,
    token,
    token::{Colon, Pub},
};

use crate::common::{
    ConspiracyAttribute, extract_conspiracy_attributes, restart_required_single_field_comparison,
};

fn restart_required(input: &mut NestableStruct) -> TokenStream {
    let comparison = build_restart_comparison(input);
    let ty = &input.ty;

    quote! {
        impl ::conspiracy::config::RestartRequired for #ty {
            // This is effectively a specialization of PartialEq, which is inlined in derive
            // generated impls so we do the same here.
            #[inline]
            fn restart_required(&self, other: &Self) -> bool {
                #comparison
            }
        }
    }
}

fn build_restart_comparison(input: &mut NestableStruct) -> TokenStream {
    let mut lineage = Vec::new();
    let mut comparisons = Vec::new();
    build_restart_comparison_for_struct(&mut lineage, &mut comparisons, input);

    if comparisons.is_empty() {
        // If no fields were marked restart required, then a restart is never required
        quote! { false }
    } else {
        quote! { #(#comparisons)||* }
    }
}

fn build_restart_comparison_for_struct(
    lineage: &mut Vec<Ident>,
    output: &mut Vec<TokenStream>,
    item: &mut NestableStruct,
) {
    for NestableField { field, nested } in &mut item.fields {
        build_restart_comparison_for_field(lineage, output, field);
        if let Some(NestedItem::Struct(child)) = nested.as_deref_mut() {
            lineage.push(field.ident.clone().expect("All fields must be named"));
            build_restart_comparison_for_struct(lineage, output, child);
            lineage.pop();
        }
    }
}

fn build_restart_comparison_for_field(
    lineage: &mut Vec<Ident>,
    output: &mut Vec<TokenStream>,
    field: &mut Field,
) {
    if let Some(attr) = extract_conspiracy_attributes(&mut field.attrs) {
        match attr {
            ConspiracyAttribute::Restart => output.push(comparison_for_field(lineage, field)),
        }
    }
}

fn comparison_for_field(lineage: &mut Vec<Ident>, field: &Field) -> TokenStream {
    let field_name = field.ident.as_ref().expect("All fields must be named");
    restart_required_single_field_comparison(if lineage.is_empty() {
        quote! { #field_name }
    } else {
        quote! { #(#lineage).*.#field_name }
    })
}

pub(super) fn config_struct(input: LegacyTokenStream) -> LegacyTokenStream {
    let input = parse_macro_input!(input as NestableStruct);
    generate_root_struct(input).into()
}

pub(super) fn config_enum(input: LegacyTokenStream) -> LegacyTokenStream {
    let input = parse_macro_input!(input as NestableEnum);
    input.expand().into()
}

fn generate_root_struct(mut input: NestableStruct) -> TokenStream {
    let mut output = restart_required(&mut input);
    output.extend(generate_compact_struct(&input));
    output.extend(generate_config_structs(input, &mut vec![]));

    output
}

fn compact_ty_name(ty: &Type) -> Ident {
    format_ident!(
        "Compact{}",
        Ident::new(&quote! { #ty }.to_string(), Span::call_site())
    )
}

fn generate_compact_struct(input: &NestableStruct) -> TokenStream {
    let mut output = TokenStream::new();
    let ty = &input.ty;
    let compact_ty = compact_ty_name(ty);

    let fields = input
        .fields
        .iter()
        .map(|NestableField { field, nested }| {
            let ty = match nested.as_deref() {
                Some(NestedItem::Struct(nested_struct)) => {
                    output.extend(generate_compact_struct(nested_struct));
                    ident_to_type(compact_ty_name(&nested_struct.ty))
                }
                _ => field.ty.clone(),
            };

            Field {
                attrs: vec![],
                vis: Visibility::Public(Pub::default()),
                mutability: FieldMutability::None,
                ident: field.ident.clone(),
                colon_token: Some(Colon::default()),
                ty,
            }
        })
        .collect::<Vec<Field>>()
        .into_iter();

    output.extend(quote! {
        pub struct #compact_ty {
            #(#fields),*
        }
    });

    let arcified_fields = input.fields.iter().map(|field| {
        let ident = &field.field.ident;
        if matches!(field.nested.as_deref(), Some(NestedItem::Struct(_))) {
            quote! { #ident: self.#ident.arcify() }
        } else {
            quote! { #ident: self.#ident }
        }
    });

    output.extend(quote! {
        impl #compact_ty {
            /// Consume this compact config to build a shared snapshot.
            pub fn arcify(self) -> std::sync::Arc<#ty> {
                std::sync::Arc::new(#ty {
                    #(#arcified_fields),*
                })
            }
        }
    });

    output
}

fn generate_config_structs(input: NestableStruct, lineage: &mut Vec<(Ident, Type)>) -> TokenStream {
    let mut output = TokenStream::new();
    let fields = input
        .fields
        .iter()
        .map(|NestableField { field, nested }| {
            match nested.as_deref() {
                Some(NestedItem::Struct(nested)) => {
                    lineage.push((
                        field
                            .ident
                            .clone()
                            .expect("At this stage, only named fields can be present"),
                        input.ty.clone(),
                    ));
                    output.extend(impl_as_field_for_lineage(lineage, nested));
                    output.extend(generate_config_structs(nested.clone(), lineage));
                    lineage.pop();
                }
                Some(NestedItem::Enum(child)) => output.extend(child.expand()),
                None => (),
            }
            field
        })
        .cloned()
        .collect::<Vec<Field>>()
        .into_iter();

    let attrs = input.attrs;
    let vis = input.vis;
    let struct_token = input.struct_token;
    let ty = input.ty;

    output.extend(quote! {
        #[derive(Clone, PartialEq)]
        #(#attrs)*
        #vis #struct_token #ty {
            #(#fields),*
        }
    });

    let compact_ty = compact_ty_name(&ty);
    let compacted_fields = input.fields.iter().map(|field| {
        let ident = &field.field.ident;
        if matches!(field.nested.as_deref(), Some(NestedItem::Struct(_))) {
            quote! { #ident: self.#ident.compact() }
        } else {
            quote! { #ident: self.#ident.clone() }
        }
    });

    output.extend(quote! {
        impl #ty {
            /// Return a new snapshot with the edits applied, leaving this snapshot unchanged.
            #[must_use]
            pub fn edited(&self, edit: impl ::core::ops::FnOnce(&mut #compact_ty)) -> ::std::sync::Arc<Self> {
                let mut config = self.compact();
                edit(&mut config);
                config.arcify()
            }

            /// Create an owned compact config for editing in stages.
            pub fn compact(&self) -> #compact_ty {
                #compact_ty {
                    #(#compacted_fields),*
                }
            }
        }
    });

    output
}

fn impl_as_field_for_lineage(lineage: &[(Ident, Type)], nested: &NestableStruct) -> TokenStream {
    let mut output = TokenStream::new();

    for i in (0..lineage.len()).rev() {
        output.extend(impl_as_field(&lineage[i..], nested.ty.clone()));
    }

    output
}

fn impl_as_field(lineage: &[(Ident, Type)], child_ty: Type) -> TokenStream {
    let root_ty = lineage[0].1.clone();
    let lineage = lineage.iter().map(|ancestor| ancestor.0.clone());

    let fields = quote! {
        #(#lineage).*
    };

    quote! {
        impl ::conspiracy::config::AsField<#child_ty> for #root_ty {
            // One-liner, no reason not to inline
            #[inline]
            fn share(&self) -> std::sync::Arc<#child_ty> {
                self.#fields.clone()
            }
        }
    }
}

#[derive(Clone)]
struct NestableStruct {
    attrs: Vec<Attribute>,
    vis: Visibility,
    struct_token: Token![struct],
    ty: Type,
    _brace_token: token::Brace,
    fields: Punctuated<NestableField, Token![,]>,
}

// This is a proc macro, any overhead that is maybe suboptimal isn't relevant in real-world terms.
#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
struct NestableField {
    field: Field,
    nested: Option<Box<NestedItem>>,
}

#[derive(Clone)]
enum NestedItem {
    Struct(NestableStruct),
    Enum(NestableEnum),
}

impl NestedItem {
    fn parse_optional(input: ParseStream) -> syn::Result<Option<Self>> {
        let look = input.fork();
        look.call(Attribute::parse_outer)?;
        look.parse::<Visibility>()?;
        if look.peek(Token![struct]) {
            Ok(Some(Self::Struct(input.parse()?)))
        } else if look.peek(Token![enum]) {
            Ok(Some(Self::Enum(input.parse()?)))
        } else {
            Ok(None)
        }
    }

    fn ty(&self) -> &Type {
        match self {
            Self::Struct(item) => &item.ty,
            Self::Enum(item) => &item.ty,
        }
    }
}

#[derive(Clone)]
struct NestableEnum {
    ty: Type,
    definition: TokenStream,
    children: Vec<NestedItem>,
}

impl NestableEnum {
    fn expand(&self) -> TokenStream {
        let mut output = self.definition.clone();
        for child in &self.children {
            output.extend(match child {
                NestedItem::Struct(item) => generate_root_struct(item.clone()),
                NestedItem::Enum(item) => item.expand(),
            });
        }
        output
    }
}

fn parse_comma_list<T>(
    input: ParseStream,
    mut parse: impl FnMut(ParseStream) -> syn::Result<T>,
) -> syn::Result<Punctuated<T, Token![,]>> {
    let mut items = Punctuated::new();
    while !input.is_empty() {
        items.push_value(parse(input)?);
        if !input.is_empty() {
            items.push_punct(input.parse()?);
        }
    }
    Ok(items)
}

impl Parse for NestableEnum {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let attrs = input.call(Attribute::parse_outer)?;
        let vis: Visibility = input.parse()?;
        input.parse::<Token![enum]>()?;
        let name: Ident = input.parse()?;
        let body;
        braced!(body in input);
        let mut children = Vec::new();
        let variants = parse_comma_list(&body, |input| {
            let attrs = input.call(Attribute::parse_outer)?;
            let ident: Ident = input.parse()?;
            let fields;
            let payload = if input.peek(token::Paren) {
                parenthesized!(fields in input);
                let types = parse_comma_list(&fields, |input| {
                    if let Some(child) = NestedItem::parse_optional(input)? {
                        let ty = child.ty();
                        let tokens = quote!(#ty);
                        children.push(child);
                        Ok(tokens)
                    } else {
                        let field = Field::parse_unnamed(input)?;
                        Ok(quote!(#field))
                    }
                })?;
                quote!((#types))
            } else if input.peek(token::Brace) {
                braced!(fields in input);
                let named = parse_comma_list(&fields, |input| {
                    let NestableField { field, nested } = NestableField::parse_named(input)?;
                    if let Some(child) = nested {
                        children.push(*child);
                    }
                    Ok(field)
                })?;
                quote!({ #named })
            } else {
                TokenStream::new()
            };
            let discriminant = if input.peek(Token![=]) {
                let eq: Token![=] = input.parse()?;
                let value: Expr = input.parse()?;
                quote!(#eq #value)
            } else {
                TokenStream::new()
            };
            Ok(quote!(#(#attrs)* #ident #payload #discriminant))
        })?;
        Ok(Self {
            ty: ident_to_type(name.clone()),
            definition: quote!(#[derive(Clone, PartialEq)] #(#attrs)* #vis enum #name { #variants }),
            children,
        })
    }
}

impl Parse for NestableStruct {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let raw_fields;
        Ok(NestableStruct {
            attrs: input.call(Attribute::parse_outer)?,
            vis: input.parse()?,
            struct_token: input.parse()?,
            ty: ident_to_type(input.parse()?),
            _brace_token: braced!(raw_fields in input),
            fields: raw_fields.parse_terminated(NestableField::parse, Token![,])?,
        })
    }
}

impl Parse for NestableField {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut parsed = Self::parse_named(input)?;
        if matches!(parsed.nested.as_deref(), Some(NestedItem::Struct(_))) {
            parsed.field.ty = wrap_in_arc(parsed.field.ty);
        }
        Ok(parsed)
    }
}

impl NestableField {
    // Here we mostly mirror [`syn::data::Field::parse_named`]
    fn parse_named(input: ParseStream) -> syn::Result<Self> {
        let attrs = input.call(Attribute::parse_outer)?;
        let vis: Visibility = input.parse()?;
        let ident = input.parse()?;
        let colon_token: Token![:] = input.parse()?;

        let nested = NestedItem::parse_optional(input)?;
        let ty = if let Some(child) = &nested {
            child.ty().clone()
        } else {
            input.parse()?
        };

        let field = Field {
            attrs,
            vis,
            mutability: FieldMutability::None,
            ident: Some(ident),
            colon_token: Some(colon_token),
            ty,
        };

        Ok(Self {
            field,
            nested: nested.map(Box::new),
        })
    }
}

fn ident_to_type(ident: Ident) -> Type {
    syn::parse_quote! { #ident }
}

fn wrap_in_arc(ty: Type) -> Type {
    parse_quote! {
        std::sync::Arc<#ty>
    }
}

pub(super) fn full_serde(_attr: LegacyTokenStream, item: LegacyTokenStream) -> LegacyTokenStream {
    let item = TokenStream::from(item);
    LegacyTokenStream::from(quote! {
        #[derive(::serde::Serialize, ::serde::Deserialize)]
        #item
    })
}

pub(super) fn full_serde_as(
    _attr: LegacyTokenStream,
    item: LegacyTokenStream,
) -> LegacyTokenStream {
    let item = TokenStream::from(item);
    LegacyTokenStream::from(quote! {
        #[serde_with::serde_as]
        #[derive(::serde::Serialize, ::serde::Deserialize)]
        #item
    })
}
