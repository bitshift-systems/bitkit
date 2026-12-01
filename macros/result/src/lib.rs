use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote};
use syn::{Data, DataStruct, DeriveInput, Fields, Ident, LitStr, Path, parse_macro_input};

#[derive(Default)]
struct Args {
    code: Option<LitStr>,
    message: Option<LitStr>,
    status_code: Option<Ident>,
    result_crate: Option<Path>,
}

impl Args {
    fn parse(&mut self, meta: syn::meta::ParseNestedMeta) -> syn::Result<()> {
        if meta.path.is_ident("code") {
            self.code = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("message") {
            self.message = Some(meta.value()?.parse()?);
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

#[proc_macro_attribute]
pub fn error(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut args = Args::default();
    let parser = syn::meta::parser(|meta| args.parse(meta));
    parse_macro_input!(attr with parser);
    let input = parse_macro_input!(item as DeriveInput);
    expand(args, input).unwrap_or_else(syn::Error::into_compile_error).into()
}

fn expand(args: Args, input: DeriveInput) -> syn::Result<TokenStream2> {
    let result_crate = args.result_crate.map(|p| quote!(#p)).unwrap_or_else(crate_path);
    let ident = &input.ident;
    let (ig, tg, wc) = input.generics.split_for_impl();

    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new_spanned(
            input,
            "`error` macro can only be applied to structs",
        ));
    };

    let code = args.code.map(|s| s.value()).unwrap_or_else(|| default_code(ident));
    let msg = args.message.ok_or_else(|| syn::Error::new(Span::call_site(), "missing `message`"))?;
    let (pat, fmt) = bind_fields(&data.fields, &msg);
    let status = status_fn(&result_crate, args.status_code)?;

    Ok(quote! {
        #input

        #[allow(unused_variables)]
        impl #ig ::core::fmt::Display for #ident #tg #wc {
            fn fmt(&self, __formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                let Self #pat = self;
                ::core::write!(__formatter, #fmt)
            }
        }

        impl #ig #result_crate::Error for #ident #tg #wc {
            fn code(&self) -> &'static str {
                #code
            }

            fn message(&self) -> ::std::string::String {
                std::string::ToString::to_string(self)
            }

            #status
        }
    })
}

/// destructures self so the format string can capture fields inline.
/// tuple fields: `{0:?}` becomes `{__0:?}`, bound by `let Self(__0, ..) = self`
fn bind_fields(fields: &Fields, msg: &LitStr) -> (TokenStream2, LitStr) {
    match fields {
        Fields::Named(f) => {
            let names = f.named.iter().map(|f| f.ident.as_ref().unwrap());
            (quote!({ #(#names),* }), msg.clone())
        }
        Fields::Unnamed(f) => {
            let names = (0..f.unnamed.len()).map(|i| format_ident!("__{i}"));
            (quote!(( #(#names),* )), LitStr::new(&rewrite_positional(&msg.value()), msg.span()))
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

fn status_fn(_krate: &TokenStream2, status: Option<Ident>) -> syn::Result<TokenStream2> {
    match status {
        None => Ok(quote!()), // trait default
        #[cfg(feature = "http")]
        Some(s) => Ok(quote! { fn status_code(&self) -> #_krate::StatusCode { #_krate::StatusCode::#s } }),
        #[cfg(not(feature = "http"))]
        Some(s) => Err(syn::Error::new_spanned(s, "`status_code` needs bitkit-result's `http` feature")),
    }
}

/// works whether the user depends on `bitkit` or `bitkit-result` directly
fn crate_path() -> TokenStream2 {
    use proc_macro_crate::{crate_name, FoundCrate::*};
    match (crate_name("bitkit-result"), crate_name("bitkit")) {
        (Ok(Itself), _) => quote!(::bitkit_result),
        (Ok(Name(n)), _) => { let n = format_ident!("{n}"); quote!(::#n) }
        (_, Ok(Name(n))) => { let n = format_ident!("{n}"); quote!(::#n::result) }
        _ => quote!(::bitkit::result),
    }
}

fn default_code(ident: &Ident) -> String {
    let name = ident.to_string();
    let name = name.strip_suffix("Error").unwrap_or(&name);
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 { out.push('_') }
        out.push(c.to_ascii_uppercase());
    }
    out
}
