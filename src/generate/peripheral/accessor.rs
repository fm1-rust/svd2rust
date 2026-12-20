use proc_macro2::{Ident, Span, TokenStream};
use quote::{quote, ToTokens};

use crate::util::unsuffixed;

#[derive(Clone, Debug)]
pub enum Accessor {
    Reg(RegAccessor),
    Array(ArrayAccessor),
    ArrayElem(ArrayElemAccessor),
}

#[derive(Clone, Debug)]
pub enum AccessType {
    Ref(Accessor),
    RawRef(Accessor),
}

impl Accessor {
    pub fn raw_if(self, flag: bool) -> AccessType {
        if flag {
            AccessType::RawRef(self)
        } else {
            AccessType::Ref(self)
        }
    }
}

impl AccessType {
    // Use the expanded field's offset, including for individually emitted
    // array elements. Pointer::add would require a Rust allocation covering
    // the range from the block base through the requested register.
    pub fn pointer_tokens(&self, offset: u32) -> TokenStream {
        let (Self::Ref(accessor) | Self::RawRef(accessor)) = self;
        let offset = unsuffixed(offset);
        match accessor {
            Accessor::Reg(RegAccessor { doc, name, ty, .. }) => quote! {
                #[doc = #doc]
                #[inline(always)]
                pub const fn #name(&self) -> crate::generic::RegRef<'_, #ty> {
                    let ptr = self.ptr.wrapping_add(#offset);
                    crate::generic::RegRef::new(self, unsafe { #ty::from_ptr(ptr) })
                }
            },
            Accessor::Array(ArrayAccessor {
                doc,
                name,
                ty,
                dim,
                increment,
                note,
                ..
            }) => {
                let name_iter = Ident::new(&format!("{name}_iter"), Span::call_site());
                let dim = unsuffixed(*dim);
                let increment = unsuffixed(*increment);
                let note = note.as_ref().map(|note| {
                    quote! {
                        #[doc = ""]
                        #[doc = #note]
                    }
                });
                quote! {
                    #[doc = #doc]
                    #note
                    #[inline(always)]
                    pub const fn #name(&self, n: usize) -> crate::generic::RegRef<'_, #ty> {
                        assert!(n < #dim);
                        let ptr = self.ptr.wrapping_add(#offset).wrapping_add(n * #increment);
                        crate::generic::RegRef::new(self, unsafe { #ty::from_ptr(ptr) })
                    }
                    #[doc = "Iterator for array of:"]
                    #[doc = #doc]
                    #[inline(always)]
                    pub fn #name_iter(&self) -> impl Iterator<Item = crate::generic::RegRef<'_, #ty>> {
                        (0..#dim).map(move |n| self.#name(n))
                    }
                }
            }
            Accessor::ArrayElem(ArrayElemAccessor {
                doc,
                name,
                ty,
                basename,
                i,
            }) => {
                let i = unsuffixed(*i as u64);
                quote! {
                    #[doc = #doc]
                    #[inline(always)]
                    pub const fn #name(&self) -> crate::generic::RegRef<'_, #ty> {
                        self.#basename(#i)
                    }
                }
            }
        }
    }

    pub fn raw(self) -> Self {
        match self {
            Self::RawRef(_) => self,
            Self::Ref(a) => Self::RawRef(a),
        }
    }
}

impl ToTokens for AccessType {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        match self {
            Self::Ref(Accessor::Reg(RegAccessor { doc, name, ty, .. })) => {
                quote! {
                    #[doc = #doc]
                    #[inline(always)]
                    pub const fn #name(&self) -> &#ty {
                        &self.#name
                    }
                }
            }
            Self::RawRef(Accessor::Reg(RegAccessor {
                doc,
                name,
                ty,
                offset,
            })) => {
                let offset = (*offset != 0).then(|| unsuffixed(*offset)).map(|o| quote!(.add(#o)));
                quote! {
                    #[doc = #doc]
                    #[inline(always)]
                    pub const fn #name(&self) -> &#ty {
                        unsafe { &*core::ptr::from_ref(self).cast::<u8>() #offset .cast() }
                    }
                }
            }
            Self::Ref(Accessor::Array(ArrayAccessor { doc, name, ty, note, .. })) => {
                let name_iter = Ident::new(&format!("{name}_iter"), Span::call_site());
                let note = note.as_ref().map(|note| quote! {
                    #[doc = ""]
                    #[doc = #note]
                });
                quote! {
                    #[doc = #doc]
                    #note
                    #[inline(always)]
                    pub const fn #name(&self, n: usize) -> &#ty {
                        &self.#name[n]
                    }
                    #[doc = "Iterator for array of:"]
                    #[doc = #doc]
                    #[inline(always)]
                    pub fn #name_iter(&self) -> impl Iterator<Item=&#ty> {
                        self.#name.iter()
                    }
                }
            }
            Self::RawRef(Accessor::Array(ArrayAccessor {
                doc,
                name,
                ty,
                offset,
                dim,
                increment,
                note,
            })) => {
                let name_iter = Ident::new(&format!("{name}_iter"), Span::call_site());
                let offset = (*offset != 0).then(|| unsuffixed(*offset)).map(|o| quote!(.add(#o)));
                let dim = unsuffixed(*dim);
                let increment = (*increment != 1).then(|| unsuffixed(*increment)).map(|i| quote!(#i *));
                let note = note.as_ref().map(|note| quote! {
                    #[doc = ""]
                    #[doc = #note]
                });
                let cast = quote! { unsafe { &*core::ptr::from_ref(self).cast::<u8>() #offset .add(#increment n).cast() } };
                quote! {
                    #[doc = #doc]
                    #note
                    #[inline(always)]
                    pub const fn #name(&self, n: usize) -> &#ty {
                        #[allow(clippy::no_effect)]
                        [(); #dim][n];
                        #cast
                    }
                    #[doc = "Iterator for array of:"]
                    #[doc = #doc]
                    #[inline(always)]
                    pub fn #name_iter(&self) -> impl Iterator<Item=&#ty> {
                        (0..#dim).map(move |n| #cast)
                    }
                }
            }
            Self::RawRef(Accessor::ArrayElem(elem)) | Self::Ref(Accessor::ArrayElem(elem)) => {
                let ArrayElemAccessor {
                    doc,
                    name,
                    ty,
                    basename,
                    i,
                } = elem;
                let i = unsuffixed(*i as u64);
                quote! {
                    #[doc = #doc]
                    #[inline(always)]
                    pub const fn #name(&self) -> &#ty {
                        self.#basename(#i)
                    }
                }
            }
        }
        .to_tokens(tokens);
    }
}

#[derive(Clone, Debug)]
pub struct RegAccessor {
    pub doc: String,
    pub name: Ident,
    pub ty: syn::Type,
    pub offset: u32,
}

#[derive(Clone, Debug)]
pub struct ArrayAccessor {
    pub doc: String,
    pub name: Ident,
    pub ty: syn::Type,
    pub offset: u32,
    pub dim: u32,
    pub increment: u32,
    pub note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ArrayElemAccessor {
    pub doc: String,
    pub name: Ident,
    pub ty: syn::Type,
    pub basename: Ident,
    pub i: usize,
}
