//! Response envelopes: `{ "data": ... }`, and `meta` on paginated lists.

use saldo_app::page::{Page, Slice};
use serde::Serialize;
use utoipa::ToSchema;

/// A single result.
#[derive(Debug, Serialize, ToSchema)]
pub struct Data<T> {
    pub data: T,
}

/// A page of results.
#[derive(Debug, Serialize, ToSchema)]
pub struct List<T> {
    pub data: Vec<T>,
    pub meta: ListMeta,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ListMeta {
    pub page: u32,
    pub per_page: u32,
    pub total: i64,
}

/// A page of results that says whether more follow instead of a total, for
/// lists too costly to count (the transaction list).
#[derive(Debug, Serialize, ToSchema)]
pub struct SliceList<T> {
    pub data: Vec<T>,
    pub meta: SliceMeta,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SliceMeta {
    pub page: u32,
    pub per_page: u32,
    /// Another page follows this one.
    pub has_more: bool,
}

impl<T> Data<T> {
    pub fn new(data: T) -> Self {
        Self { data }
    }
}

/// `From` lets `List::from(page)` or `page.into()` convert a service page.
impl<T> From<Page<T>> for List<T> {
    fn from(page: Page<T>) -> Self {
        Self {
            data: page.items,
            meta: ListMeta {
                page: page.page,
                per_page: page.per_page,
                total: page.total,
            },
        }
    }
}

impl<T> From<Slice<T>> for SliceList<T> {
    fn from(slice: Slice<T>) -> Self {
        Self {
            data: slice.items,
            meta: SliceMeta {
                page: slice.page,
                per_page: slice.per_page,
                has_more: slice.has_more,
            },
        }
    }
}
