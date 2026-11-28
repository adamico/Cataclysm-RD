use std::path::PathBuf;

use cargo_metadata::Package;

use crate::workspace::{crate_dir, parse};

pub(crate) fn ports_file(package: &Package) -> Option<PathBuf> {
    let src = crate_dir(package).join("src");
    [src.join("ports.rs"), src.join("ports/mod.rs")]
        .into_iter()
        .find(|path| path.exists())
}

pub(crate) fn port_traits(package: &Package) -> Result<Vec<syn::ItemTrait>, String> {
    let Some(path) = ports_file(package) else {
        return Ok(Vec::new());
    };
    Ok(parse(&path)?
        .items
        .into_iter()
        .filter_map(|item| match item {
            syn::Item::Trait(item) if matches!(item.vis, syn::Visibility::Public(_)) => Some(item),
            _ => None,
        })
        .collect())
}

pub(crate) fn port_signatures(package: &Package) -> Result<String, String> {
    let traits: Vec<String> = port_traits(package)?
        .into_iter()
        .map(|mut port| {
            port.attrs.clear();
            for member in &mut port.items {
                match member {
                    syn::TraitItem::Fn(method) => {
                        method.attrs.clear();
                        method.default = None;
                        method.semi_token = Some(syn::token::Semi::default());
                    }
                    syn::TraitItem::Const(constant) => {
                        constant.attrs.clear();
                        constant.default = None;
                    }
                    syn::TraitItem::Type(associated) => {
                        associated.attrs.clear();
                        associated.default = None;
                    }
                    _ => {}
                }
            }
            prettyplease::unparse(&syn::File {
                shebang: None,
                attrs: Vec::new(),
                items: vec![syn::Item::Trait(port)],
            })
        })
        .collect();
    Ok(traits.join("\n"))
}
