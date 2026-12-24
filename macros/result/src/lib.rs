use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, Ident, LitStr, Path, Type, parse_macro_input};

#[derive(Default)]
struct Args {
    code: Option<LitStr>,
    message: Option<LitStr>,
    status_code: Option<Ident>,
    title: Option<LitStr>,
    result_crate: Option<Path>,
}

impl Args {
    fn parse(&mut self, meta: syn::meta::ParseNestedMeta) -> syn::Result<()> {
        if meta.path.is_ident("code") {
            self.code = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("message") {
            self.message = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("title") {
            self.title = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("status_code") {
            self.status_code = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("result_crate") {
            self.result_crate = Some(meta.value()?.parse()?);
        } else {
            return Err(syn::Error::new_spanned(
                meta.path,
                "Unknown attribute for `error` macro",
            ));
        }
        Ok(())
    }
}

/// One `match` arm per error shape. A struct is treated as a single-variant
/// enum whose path is `Self`, so both share the same codegen.
struct Arm {
    /// `Self` for structs, `Self::Variant` for enum variants.
    path: TokenStream2,
    /// Field bindings, e.g. `(__0, __1)` or `{ id }`.
    pat: TokenStream2,
    /// The message, with positional fields rewritten to match `pat`.
    fmt: LitStr,
    code: String,
    status_code: Option<Ident>,
    title: Option<LitStr>,
    /// Set by `#[from]` on the arm's only field.
    from: Option<FromImpl>,
}

/// A `From<ty>` impl for one arm: `fn from(value: ty) -> Self { #ctor }`.
struct FromImpl {
    ty: Type,
    ctor: TokenStream2,
}

#[proc_macro_attribute]
pub fn error(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut args = Args::default();
    let parser = syn::meta::parser(|meta| args.parse(meta));
    parse_macro_input!(attr with parser);
    let input = parse_macro_input!(item as DeriveInput);
    expand(args, input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand(mut args: Args, mut input: DeriveInput) -> syn::Result<TokenStream2> {
    let result_crate = args
        .result_crate
        .take()
        .map(|p| quote!(#p))
        .unwrap_or_else(crate_path);
    let arms = arms(args, &mut input)?;

    let ident = &input.ident;
    let (ig, tg, wc) = input.generics.split_for_impl();

    let display = arms
        .iter()
        .map(|Arm { path, pat, fmt, .. }| quote!(#path #pat => ::core::write!(__formatter, #fmt)));
    let code = arms
        .iter()
        .map(|Arm { path, code, .. }| quote!(#path { .. } => #code));
    let status = status_fn(&result_crate, &arms)?;
    let title = title_fn(&result_crate, &arms)?;
    let from = arms
        .iter()
        .filter_map(|a| a.from.as_ref())
        .map(|FromImpl { ty, ctor }| {
            quote! {
                impl #ig ::core::convert::From<#ty> for #ident #tg #wc {
                    fn from(value: #ty) -> Self {
                        #ctor
                    }
                }
            }
        });

    Ok(quote! {
        #input

        #[allow(unused_variables)]
        impl #ig ::core::fmt::Display for #ident #tg #wc {
            fn fmt(&self, __formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                match self {
                    #(#display,)*
                }
            }
        }

        impl #ig #result_crate::Error for #ident #tg #wc {
            fn code(&self) -> &'static str {
                match self {
                    #(#code,)*
                }
            }

            fn message(&self) -> ::std::string::String {
                ::std::string::ToString::to_string(self)
            }

            #status
            #title
        }

        #(#from)*
    })
}

fn arms(args: Args, input: &mut DeriveInput) -> syn::Result<Vec<Arm>> {
    let ident = &input.ident;

    match &mut input.data {
        Data::Struct(data) => {
            let msg = args
                .message
                .ok_or_else(|| syn::Error::new(Span::call_site(), "missing `message`"))?;
            let path = quote!(Self);
            let from = take_from(&mut data.fields, &path)?;
            let (pat, fmt) = bind_fields(&data.fields, &msg);
            Ok(vec![Arm {
                from,
                path,
                pat,
                fmt,
                code: args
                    .code
                    .map(|c| c.value())
                    .unwrap_or_else(|| default_code(ident)),
                status_code: args.status_code,
                title: args.title,
            }])
        }
        Data::Enum(data) => {
            if let Some(lit) = args.message.as_ref().or(args.code.as_ref()) {
                return Err(syn::Error::new_spanned(
                    lit,
                    "`code` and `message` go on each variant's `#[error(..)]` for enums",
                ));
            }
            if data.variants.is_empty() {
                return Err(syn::Error::new_spanned(
                    ident,
                    "`error` macro can't be applied to an empty enum",
                ));
            }

            let prefix = default_code(ident);
            data.variants
                .iter_mut()
                .map(|variant| {
                    let mut attrs = variant.attrs.iter().filter(|a| a.path().is_ident("error"));
                    let (Some(attr), None) = (attrs.next(), attrs.next()) else {
                        return Err(syn::Error::new_spanned(
                            &variant.ident,
                            "each variant needs exactly one `#[error(..)]` attribute",
                        ));
                    };

                    let mut va = Args::default();
                    attr.parse_nested_meta(|meta| va.parse(meta))?;
                    if let Some(path) = va.result_crate {
                        return Err(syn::Error::new_spanned(
                            path,
                            "`result_crate` goes on the enum, not its variants",
                        ));
                    }
                    let msg = va
                        .message
                        .ok_or_else(|| syn::Error::new_spanned(attr, "missing `message`"))?;

                    // strip it, or rustc tries to resolve `#[error]` on the variant
                    variant.attrs.retain(|a| !a.path().is_ident("error"));

                    let v = &variant.ident;
                    let path = quote!(Self::#v);
                    let from = take_from(&mut variant.fields, &path)?;
                    let (pat, fmt) = bind_fields(&variant.fields, &msg);
                    Ok(Arm {
                        from,
                        path,
                        pat,
                        fmt,
                        code: va.code.map(|c| c.value()).unwrap_or_else(|| {
                            format!("{prefix}_{}", screaming_snake(&v.to_string()))
                        }),
                        // the enum-level `status_code` is the default for every variant
                        status_code: va.status_code.or_else(|| args.status_code.clone()),
                        title: va.title.or_else(|| args.title.clone()),
                    })
                })
                .collect()
        }
        Data::Union(_) => Err(syn::Error::new_spanned(
            ident,
            "`error` macro can't be applied to unions",
        )),
    }
}

/// Finds and strips `#[from]`. The marked field must be the only one, since
/// `From` has nothing to fill any other fields with.
fn take_from(fields: &mut Fields, path: &TokenStream2) -> syn::Result<Option<FromImpl>> {
    let field_count = fields.len();
    let mut found = None;

    for field in fields.iter_mut() {
        let Some(idx) = field.attrs.iter().position(|a| a.path().is_ident("from")) else {
            continue;
        };
        let attr = field.attrs.remove(idx);
        attr.meta.require_path_only()?;

        if field.attrs.iter().any(|a| a.path().is_ident("from")) {
            return Err(syn::Error::new_spanned(attr, "duplicate `#[from]`"));
        }
        if field_count != 1 {
            return Err(syn::Error::new_spanned(
                attr,
                "`#[from]` only works when it's the only field",
            ));
        }

        let ctor = match &field.ident {
            Some(name) => quote!(#path { #name: value }),
            None => quote!(#path(value)),
        };
        found = Some(FromImpl {
            ty: field.ty.clone(),
            ctor,
        });
    }

    Ok(found)
}

/// destructures self so the format string can capture fields inline.
/// tuple fields: `{0:?}` becomes `{__0:?}`, bound by `Self(__0, ..)`
fn bind_fields(fields: &Fields, msg: &LitStr) -> (TokenStream2, LitStr) {
    match fields {
        Fields::Named(f) => {
            let names = f.named.iter().map(|f| f.ident.as_ref().unwrap());
            (quote!({ #(#names),* }), msg.clone())
        }
        Fields::Unnamed(f) => {
            let names = (0..f.unnamed.len()).map(|i| format_ident!("__{i}"));
            (
                quote!(( #(#names),* )),
                LitStr::new(&rewrite_positional(&msg.value()), msg.span()),
            )
        }
        Fields::Unit => (quote!(), msg.clone()),
    }
}

fn rewrite_positional(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        match c {
            '{' if chars.peek() == Some(&'{') => out.push(chars.next().unwrap()), // escaped {{
            '{' if chars.peek().is_some_and(char::is_ascii_digit) => out.push_str("__"),
            _ => {}
        }
    }
    out
}

/// Emits `status_code` only if some arm sets one; otherwise the trait default
/// applies. Arms without one fall back to 500, matching the trait default.
#[cfg(feature = "http")]
fn status_fn(krate: &TokenStream2, arms: &[Arm]) -> syn::Result<TokenStream2> {
    if arms.iter().all(|a| a.status_code.is_none()) {
        return Ok(quote!());
    }

    let arms = arms.iter().map(
        |Arm {
             path, status_code, ..
         }| {
            let status = status_code
                .clone()
                .unwrap_or_else(|| format_ident!("INTERNAL_SERVER_ERROR"));
            quote!(#path { .. } => #krate::StatusCode::#status)
        },
    );

    Ok(quote! {
        fn status_code(&self) -> #krate::StatusCode {
            match self {
                #(#arms,)*
            }
        }
    })
}

#[cfg(not(feature = "http"))]
fn status_fn(_krate: &TokenStream2, arms: &[Arm]) -> syn::Result<TokenStream2> {
    match arms.iter().find_map(|a| a.status_code.as_ref()) {
        None => Ok(quote!()),
        Some(s) => Err(syn::Error::new_spanned(
            s,
            "`status_code` needs bitkit-result's `http` feature",
        )),
    }
}

/// Optional stable titles override the status-code reason phrase.
#[cfg(feature = "http")]
fn title_fn(krate: &TokenStream2, arms: &[Arm]) -> syn::Result<TokenStream2> {
    if arms.iter().all(|arm| arm.title.is_none()) {
        return Ok(quote!());
    }

    let arms = arms.iter().map(|arm| {
        let path = &arm.path;
        if let Some(title) = &arm.title {
            quote!(#path { .. } => #title)
        } else {
            quote!(#path { .. } => #krate::Error::status_code(self).canonical_reason().unwrap_or("HTTP error"))
        }
    });
    Ok(quote! {
        fn problem_title(&self) -> &'static str {
            match self {
                #(#arms,)*
            }
        }
    })
}

#[cfg(not(feature = "http"))]
fn title_fn(_krate: &TokenStream2, arms: &[Arm]) -> syn::Result<TokenStream2> {
    match arms.iter().find_map(|arm| arm.title.as_ref()) {
        None => Ok(quote!()),
        Some(title) => Err(syn::Error::new_spanned(
            title,
            "`title` needs bitkit-result's `http` feature",
        )),
    }
}

/// works whether the user depends on `bitkit` or `bitkit-result` directly
fn crate_path() -> TokenStream2 {
    use proc_macro_crate::{FoundCrate::*, crate_name};
    match (crate_name("bitkit-result"), crate_name("bitkit")) {
        (Ok(Itself), _) => quote!(::bitkit_result),
        (Ok(Name(n)), _) => {
            let n = format_ident!("{n}");
            quote!(::#n)
        }
        (_, Ok(Name(n))) => {
            let n = format_ident!("{n}");
            quote!(::#n::result)
        }
        _ => quote!(::bitkit::result),
    }
}

/// `InvalidUuidError` -> `INVALID_UUID`
fn default_code(ident: &Ident) -> String {
    let name = ident.to_string();
    screaming_snake(name.strip_suffix("Error").unwrap_or(&name))
}

fn screaming_snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_')
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}
