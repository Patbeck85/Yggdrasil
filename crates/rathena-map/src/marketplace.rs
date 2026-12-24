//! Marketplace Operations — Trade, Vending, BuyingStore, CashShop, Barter, Stylist.
//! Mirrors rAthena `trade`, `vending`, `buyingstore`, `cashshop` logic and
//! `item_cash.yml`, `stylist.yml`.
//! Zero unsafe_code, strict clippy, deterministic by default.

#![deny(clippy::float_arithmetic)]
use rathena_db::static_db::item_db::ItemId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::debug;

// ============================================================================
// Trade (trade.hpp / trade.cpp)
// ============================================================================

/// Trade acknowledgement response codes (mirrors `e_ack_trade_response`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TradeResponse {
    /// Trader is too far away
    TooFar = 0,
    /// Target character does not exist
    CharNotExist,
    /// Trade failed
    Failed,
    /// Trade accepted
    Accept,
    /// Trade cancelled
    Cancel,
    /// Trader is busy
    Busy,
}

/// Maximum distance between traders to enable a trade (TRADE_DISTANCE = 2).
pub const TRADE_DISTANCE: u16 = 2;

/// Item offered in a trade session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeOfferItem {
    /// Cart index (item data reference)
    pub index: i16,
    /// Amount offered
    pub amount: u16,
}

/// State of an active trade session between two players.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TradeSession {
    /// Character ID of the trade partner
    pub partner_char_id: u32,
    /// Items offered by the local player
    pub offered_items: Vec<TradeOfferItem>,
    /// Zeny offered by the local player
    pub offered_zeny: u32,
    /// Whether the local player has confirmed ("OK")
    pub local_confirmed: bool,
    /// Whether the partner has confirmed ("OK")
    pub partner_confirmed: bool,
}

impl TradeSession {
    /// Create a new trade session with the given partner.
    pub fn new(partner_char_id: u32) -> Self {
        Self {
            partner_char_id,
            ..Default::default()
        }
    }

    /// Add an item to the trade offer.
    pub fn add_offered_item(&mut self, index: i16, amount: u16) {
        self.offered_items.push(TradeOfferItem { index, amount });
    }

    /// Set offered zeny.
    pub fn set_offered_zeny(&mut self, zeny: u32) {
        self.offered_zeny = zeny;
    }

    /// Set local confirmation.
    pub fn set_local_confirmed(&mut self, confirmed: bool) {
        self.local_confirmed = confirmed;
    }

    /// Set partner confirmation.
    pub fn set_partner_confirmed(&mut self, confirmed: bool) {
        self.partner_confirmed = confirmed;
    }

    /// Whether both parties have confirmed.
    pub fn both_confirmed(&self) -> bool {
        self.local_confirmed && self.partner_confirmed
    }
}

/// Result of a trade attempt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeResult {
    /// Whether the trade succeeded
    pub success: bool,
    /// Trade response code
    pub response: TradeResponse,
    /// Zeny transferred
    pub zeny_transferred: u32,
    /// Items traded (item ID, amount)
    pub items_traded: Vec<(ItemId, u16)>,
}

/// Trade controller — manages active trade sessions.
pub struct TradeController {
    /// Active trade sessions, keyed by character ID
    sessions: HashMap<u32, TradeSession>,
}

impl Default for TradeController {
    fn default() -> Self {
        Self::new()
    }
}

impl TradeController {
    /// Create a new empty Trade controller.
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    /// Start a trade session with a partner.
    pub fn request_trade(&mut self, char_id: u32, partner_char_id: u32) -> TradeResponse {
        if self.sessions.contains_key(&char_id) {
            return TradeResponse::Busy;
        }
        self.sessions.insert(char_id, TradeSession::new(partner_char_id));
        debug!("Trade requested: {} <-> {}", char_id, partner_char_id);
        TradeResponse::Accept
    }

    /// Get an active trade session by character ID.
    pub fn get_session(&self, char_id: u32) -> Option<&TradeSession> {
        self.sessions.get(&char_id)
    }

    /// Get a mutable trade session by character ID.
    pub fn get_session_mut(&mut self, char_id: u32) -> Option<&mut TradeSession> {
        self.sessions.get_mut(&char_id)
    }

    /// Cancel a trade session.
    pub fn cancel_trade(&mut self, char_id: u32) -> bool {
        self.sessions.remove(&char_id).is_some()
    }

    /// Commit a trade — requires both parties confirmed.
    pub fn commit_trade(&mut self, char_id: u32) -> TradeResult {
        let session = match self.sessions.get(&char_id) {
            Some(s) if s.both_confirmed() => s.clone(),
            _ => {
                return TradeResult {
                    success: false,
                    response: TradeResponse::Failed,
                    zeny_transferred: 0,
                    items_traded: Vec::new(),
                };
            }
        };

        self.sessions.remove(&char_id);

        TradeResult {
            success: true,
            response: TradeResponse::Accept,
            zeny_transferred: session.offered_zeny,
            items_traded: session
                .offered_items
                .iter()
                .map(|i| (ItemId(u32::try_from(i.index.max(0)).unwrap_or(0)), i.amount))
                .collect(),
        }
    }

    /// Number of active trade sessions.
    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    /// Clear all sessions (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.sessions.clear();
        debug!("Cleared all trade sessions");
    }
}

// ============================================================================
// Vending (vending.hpp / vending.cpp)
// ============================================================================

/// Single item offered in a player's vending shop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendingItem {
    /// Cart index (item data reference)
    pub index: i16,
    /// Amount of the item for vending
    pub amount: i16,
    /// Price at which the item is sold
    pub value: u32,
}

/// Vending shop data (mirrors `s_vending`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VendingShop {
    /// Items for sale
    pub items: Vec<VendingItem>,
    /// Shop title / message
    pub title: String,
    /// Whether the shop is currently open
    pub open: bool,
}

impl VendingShop {
    /// Create a new vending shop with the given title.
    pub fn new(title: String) -> Self {
        Self {
            title,
            ..Default::default()
        }
    }

    /// Add an item to the vending shop.
    pub fn add_item(&mut self, index: i16, amount: i16, value: u32) {
        self.items.push(VendingItem { index, amount, value });
    }

    /// Open the shop.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Close the shop.
    pub fn close(&mut self) {
        self.open = false;
    }
}

/// Result of a vending purchase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendingResult {
    /// Whether the purchase succeeded
    pub success: bool,
    /// Item sold
    pub item_sold: Option<ItemId>,
    /// Amount sold
    pub amount_sold: u16,
    /// Zeny earned
    pub zeny_earned: u32,
}

/// Vending controller — manages player vending shops.
pub struct VendingController {
    /// Vending shops, keyed by character ID
    shops: HashMap<u32, VendingShop>,
}

impl Default for VendingController {
    fn default() -> Self {
        Self::new()
    }
}

impl VendingController {
    /// Create a new empty Vending controller.
    pub fn new() -> Self {
        Self { shops: HashMap::new() }
    }

    /// Open a vending shop for a character.
    pub fn open_shop(&mut self, char_id: u32, title: String) -> bool {
        if self.shops.contains_key(&char_id) {
            return false;
        }
        let mut shop = VendingShop::new(title);
        shop.open();
        self.shops.insert(char_id, shop);
        debug!("Vending shop opened for char {}", char_id);
        true
    }

    /// Close a vending shop.
    pub fn close_shop(&mut self, char_id: u32) -> bool {
        if let Some(shop) = self.shops.get_mut(&char_id) {
            shop.close();
            return true;
        }
        false
    }

    /// Remove a vending shop entirely.
    pub fn remove_shop(&mut self, char_id: u32) -> bool {
        self.shops.remove(&char_id).is_some()
    }

    /// Get a vending shop by character ID (mutable).
    pub fn get_shop_mut(&mut self, char_id: u32) -> Option<&mut VendingShop> {
        self.shops.get_mut(&char_id)
    }

    /// Get a vending shop by character ID.
    pub fn get_shop(&self, char_id: u32) -> Option<&VendingShop> {
        self.shops.get(&char_id)
    }

    /// Find any open vending shop (excluding the given character).
    /// Returns (vendor_char_id, shop_title) if found.
    pub fn find_open_shop(&self, exclude_char_id: u32) -> Option<(u32, String)> {
        for (cid, shop) in &self.shops {
            if *cid != exclude_char_id && shop.open {
                return Some((*cid, shop.title.clone()));
            }
        }
        None
    }

    /// Purchase an item from a vending shop.
    pub fn purchase(&self, vendor_char_id: u32, item_index: usize, amount: u16, buyer_zeny: u32) -> VendingResult {
        let shop = match self.shops.get(&vendor_char_id) {
            Some(s) if s.open => s,
            _ => {
                return VendingResult {
                    success: false,
                    item_sold: None,
                    amount_sold: 0,
                    zeny_earned: 0,
                };
            }
        };

        let item = match shop.items.get(item_index) {
            Some(i) => i,
            None => {
                return VendingResult {
                    success: false,
                    item_sold: None,
                    amount_sold: 0,
                    zeny_earned: 0,
                };
            }
        };

        let total_price = item.value.saturating_mul(amount.cast_signed().try_into().unwrap_or(0));
        if buyer_zeny < total_price {
            return VendingResult {
                success: false,
                item_sold: None,
                amount_sold: 0,
                zeny_earned: 0,
            };
        }

        let item_id = ItemId(u32::try_from(item.index.max(0)).unwrap_or(0));
        VendingResult {
            success: true,
            item_sold: Some(item_id),
            amount_sold: amount,
            zeny_earned: total_price,
        }
    }

    /// Number of vending shops.
    pub fn shop_count(&self) -> usize {
        self.shops.len()
    }

    /// Clear all shops (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.shops.clear();
        debug!("Cleared all vending shops");
    }
}

// ============================================================================
// BuyingStore (buyingstore.hpp / buyingstore.cpp)
// ============================================================================

/// Maximum buying store slots (MAX_BUYINGSTORE_SLOTS = 5).
pub const MAX_BUYINGSTORE_SLOTS: u8 = 5;

/// Single item wanted in a buying store.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuyingStoreItem {
    /// Price offered per item
    pub price: i32,
    /// Amount wanted
    pub amount: u16,
    /// Item ID wanted
    pub nameid: ItemId,
}

/// Buying store data (mirrors `s_buyingstore`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BuyingStore {
    /// Items wanted (max MAX_BUYINGSTORE_SLOTS)
    pub items: Vec<BuyingStoreItem>,
    /// Maximum zeny to spend
    pub zenylimit: i32,
    /// Number of slots used
    pub slots: u8,
}

impl BuyingStore {
    /// Create a new buying store.
    pub fn new(zenylimit: i32) -> Self {
        Self {
            zenylimit,
            ..Default::default()
        }
    }

    /// Add a wanted item to the buying store.
    pub fn add_wanted_item(&mut self, price: i32, amount: u16, nameid: ItemId) -> bool {
        if self.slots >= MAX_BUYINGSTORE_SLOTS {
            return false;
        }
        self.items.push(BuyingStoreItem { price, amount, nameid });
        self.slots = self.slots.saturating_add(1);
        true
    }
}

/// Autotrade entry (mirrors `s_autotrade_entry`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutotradeEntry {
    /// Cart inventory ID / item entry ID
    pub cartinventory_id: u32,
    /// Amount
    pub amount: u16,
    /// Price
    pub price: u32,
    /// Item index in cart
    pub index: u16,
    /// Item ID
    pub item_id: ItemId,
}

/// Autotrader data (mirrors `s_autotrader`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Autotrader {
    /// Vendor/buyer ID
    pub id: u32,
    /// Account ID
    pub account_id: u32,
    /// Character ID
    pub char_id: u32,
    /// Map location
    pub map: i32,
    /// X location
    pub x: u16,
    /// Y location
    pub y: u16,
    /// Sex
    pub sex: u8,
    /// Body direction
    pub dir: u8,
    /// Head direction
    pub head_dir: u8,
    /// Is sitting
    pub sit: u8,
    /// Store name/title
    pub title: String,
    /// Maximum zeny to spend (BuyingStore)
    pub limit: u32,
    /// Number of items in store
    pub count: u16,
    /// Store details (entries)
    pub entries: Vec<AutotradeEntry>,
    /// Associated session data (not owned here)
    pub has_session: bool,
}

/// Result of a buying store purchase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuyingStoreResult {
    /// Whether the purchase succeeded
    pub success: bool,
    /// Item bought
    pub item_bought: Option<ItemId>,
    /// Amount bought
    pub amount_bought: u16,
    /// Zeny spent
    pub zeny_spent: u32,
}

/// BuyingStore controller — manages player buying stores.
pub struct BuyingStoreController {
    /// Buying stores, keyed by character ID
    stores: HashMap<u32, BuyingStore>,
    /// Autotraders, keyed by vendor/buyer ID
    autotraders: HashMap<u32, Autotrader>,
}

impl Default for BuyingStoreController {
    fn default() -> Self {
        Self::new()
    }
}

impl BuyingStoreController {
    /// Create a new empty BuyingStore controller.
    pub fn new() -> Self {
        Self {
            stores: HashMap::new(),
            autotraders: HashMap::new(),
        }
    }

    /// Create a buying store for a character.
    pub fn create_store(&mut self, char_id: u32, zenylimit: i32) -> bool {
        if self.stores.contains_key(&char_id) {
            return false;
        }
        self.stores.insert(char_id, BuyingStore::new(zenylimit));
        debug!("Buying store created for char {} with zenylimit {}", char_id, zenylimit);
        true
    }

    /// Close a buying store.
    pub fn close_store(&mut self, char_id: u32) -> bool {
        self.stores.remove(&char_id).is_some()
    }

    /// Get a buying store by character ID.
    pub fn get_store(&self, char_id: u32) -> Option<&BuyingStore> {
        self.stores.get(&char_id)
    }

    /// Get a mutable buying store by character ID.
    pub fn get_store_mut(&mut self, char_id: u32) -> Option<&mut BuyingStore> {
        self.stores.get_mut(&char_id)
    }

    /// Find a buying store that has a specific wanted item index.
    /// Returns (buyer_char_id, price_per_item) if found.
    pub fn find_store_with_wanted(&self, wanted_index: usize) -> Option<(u32, i32)> {
        for (cid, store) in &self.stores {
            if let Some(wanted) = store.items.get(wanted_index) {
                return Some((*cid, wanted.price));
            }
        }
        None
    }

    /// Add a wanted item to a buying store.
    pub fn add_wanted_item(&mut self, char_id: u32, price: i32, amount: u16, nameid: ItemId) -> bool {
        let store = match self.stores.get_mut(&char_id) {
            Some(s) => s,
            None => return false,
        };
        store.add_wanted_item(price, amount, nameid)
    }

    /// Register an autotrader.
    pub fn register_autotrader(&mut self, trader: Autotrader) -> bool {
        let id = trader.id;
        if self.autotraders.contains_key(&id) {
            return false;
        }
        self.autotraders.insert(id, trader);
        true
    }

    /// Get an autotrader by ID.
    pub fn get_autotrader(&self, id: u32) -> Option<&Autotrader> {
        self.autotraders.get(&id)
    }

    /// Purchase from a buying store (seller sells to buyer's store).
    pub fn sell_to_buying_store(
        &self,
        buyer_char_id: u32,
        wanted_index: usize,
        amount: u16,
        seller_zeny: u32,
    ) -> BuyingStoreResult {
        let store = match self.stores.get(&buyer_char_id) {
            Some(s) => s,
            None => {
                return BuyingStoreResult {
                    success: false,
                    item_bought: None,
                    amount_bought: 0,
                    zeny_spent: 0,
                };
            }
        };

        let wanted = match store.items.get(wanted_index) {
            Some(w) => w,
            None => {
                return BuyingStoreResult {
                    success: false,
                    item_bought: None,
                    amount_bought: 0,
                    zeny_spent: 0,
                };
            }
        };

        // price is i32, ensure non-negative
        let price = if wanted.price < 0 {
            0
        } else {
            u32::try_from(wanted.price).unwrap_or(0)
        };
        let total_price = price.saturating_mul(amount.cast_signed().try_into().unwrap_or(0));

        if store.zenylimit < i32::try_from(total_price).unwrap_or(i32::MAX) {
            return BuyingStoreResult {
                success: false,
                item_bought: None,
                amount_bought: 0,
                zeny_spent: 0,
            };
        }

        if seller_zeny < total_price {
            return BuyingStoreResult {
                success: false,
                item_bought: None,
                amount_bought: 0,
                zeny_spent: 0,
            };
        }

        BuyingStoreResult {
            success: true,
            item_bought: Some(wanted.nameid),
            amount_bought: amount,
            zeny_spent: total_price,
        }
    }

    /// Number of buying stores.
    pub fn store_count(&self) -> usize {
        self.stores.len()
    }

    /// Number of autotraders.
    pub fn autotrader_count(&self) -> usize {
        self.autotraders.len()
    }

    /// Clear all stores and autotraders (e.g. on map unload).
    pub fn clear_all(&mut self) {
        self.stores.clear();
        self.autotraders.clear();
        debug!("Cleared all buying stores and autotraders");
    }
}

// ============================================================================
// CashShop (cashshop.hpp / cashshop.cpp + item_cash.yml)
// ============================================================================

/// Cash shop tabs (mirrors `e_cash_shop_tab`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CashShopTab {
    New = 0,
    Hot,
    Limited,
    Rental,
    Permanent,
    Scrolls,
    Consumables,
    Other,
    Sale,
    Max,
}

impl CashShopTab {
    /// Convert from u16 (tab constant).
    pub fn from_u16(value: u16) -> Option<Self> {
        match value {
            0 => Some(CashShopTab::New),
            1 => Some(CashShopTab::Hot),
            2 => Some(CashShopTab::Limited),
            3 => Some(CashShopTab::Rental),
            4 => Some(CashShopTab::Permanent),
            5 => Some(CashShopTab::Scrolls),
            6 => Some(CashShopTab::Consumables),
            7 => Some(CashShopTab::Other),
            8 => Some(CashShopTab::Sale),
            9 => Some(CashShopTab::Max),
            _ => None,
        }
    }

    /// Convert to u16.
    pub fn as_u16(self) -> u16 {
        self as u16
    }
}

/// Cash shop buy result codes (mirrors `CASHSHOP_BUY_RESULT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CashShopBuyResult {
    Success = 0x0,
    ErrorSystem = 0x1,
    ErrorShorttageCash = 0x2,
    ErrorUnknownItem = 0x3,
    ErrorInventoryWeight = 0x4,
    ErrorInventoryItemCnt = 0x5,
    ErrorPcState = 0x6,
    ErrorOverProductTotalCnt = 0x7,
    ErrorSomeBuyFailure = 0x8,
    ErrorRuneOvercount = 0x9,
    ErrorEachItemOvercount = 0xa,
    ErrorUnknown = 0xb,
    ErrorBusy = 0xc,
}

/// Single cash shop item (mirrors `s_cash_item`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashItem {
    /// Item ID
    pub nameid: ItemId,
    /// Price in cash points
    pub price: u32,
}

/// Cash shop tab with items (mirrors `s_cash_item_tab`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashItemTab {
    /// Tab
    pub tab: CashShopTab,
    /// Items in this tab
    pub items: Vec<CashItem>,
}

/// Cash shop database entry (mirrors `CashShopDatabase` / `ITEM_CASH_DB`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashShopEntry {
    /// Tab
    pub tab: CashShopTab,
    /// Items
    pub items: Vec<CashItem>,
}

/// Result of a cash shop purchase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashShopResult {
    /// Whether the purchase succeeded
    pub success: bool,
    /// Buy result code
    pub buy_result: CashShopBuyResult,
    /// Item purchased
    pub item_purchased: Option<ItemId>,
    /// Cash points spent
    pub cash_spent: u32,
}

/// CashShop controller — manages cash shop tabs and items.
pub struct CashShopController {
    /// Cash shop tabs, keyed by tab ID
    tabs: HashMap<u16, CashItemTab>,
}

impl Default for CashShopController {
    fn default() -> Self {
        Self::new()
    }
}

impl CashShopController {
    /// Create a new empty CashShop controller.
    pub fn new() -> Self {
        Self { tabs: HashMap::new() }
    }

    /// Register a cash shop tab with items.
    pub fn register_tab(&mut self, tab: CashItemTab) -> bool {
        let id = tab.tab.as_u16();
        if self.tabs.contains_key(&id) {
            return false;
        }
        debug!("Registered cash shop tab {}", id);
        self.tabs.insert(id, tab);
        true
    }

    /// Get a cash shop tab by ID.
    pub fn get_tab(&self, tab_id: u16) -> Option<&CashItemTab> {
        self.tabs.get(&tab_id)
    }

    /// Find an item in a tab by item ID.
    pub fn find_item_in_tab(&self, tab_id: u16, nameid: ItemId) -> Option<&CashItem> {
        let tab = self.tabs.get(&tab_id)?;
        tab.items.iter().find(|i| i.nameid == nameid)
    }

    /// Purchase an item from the cash shop.
    pub fn purchase(&self, tab_id: u16, nameid: ItemId, amount: u16, cash_balance: u32) -> CashShopResult {
        let item = match self.find_item_in_tab(tab_id, nameid) {
            Some(i) => i,
            None => {
                return CashShopResult {
                    success: false,
                    buy_result: CashShopBuyResult::ErrorUnknownItem,
                    item_purchased: None,
                    cash_spent: 0,
                };
            }
        };

        let total_price = item.price.saturating_mul(amount.cast_signed().try_into().unwrap_or(0));
        if cash_balance < total_price {
            return CashShopResult {
                success: false,
                buy_result: CashShopBuyResult::ErrorShorttageCash,
                item_purchased: None,
                cash_spent: 0,
            };
        }

        CashShopResult {
            success: true,
            buy_result: CashShopBuyResult::Success,
            item_purchased: Some(nameid),
            cash_spent: total_price,
        }
    }

    /// Number of registered tabs.
    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    /// Clear all tabs (e.g. on DB reload).
    pub fn clear_all(&mut self) {
        self.tabs.clear();
        debug!("Cleared all cash shop tabs");
    }
}

// ============================================================================
// Stylist (stylist.yml)
// ============================================================================

/// Costs for a stylist option (human or doram).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StylistCosts {
    /// Required zeny
    pub price: u32,
    /// Required item ID (0 = none)
    pub required_item: u32,
    /// Required item box ID (0 = none)
    pub required_item_box: u32,
}

/// A stylist option (mirrors stylist.yml Options entry).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StylistOption {
    /// Client-side index of the option
    pub index: u16,
    /// Value of the look (can also be an item ID)
    pub value: u32,
    /// Costs for human players
    pub costs_human: StylistCosts,
    /// Costs for doram players
    pub costs_doram: StylistCosts,
}

/// Stylist look entry (mirrors stylist.yml Look entry).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StylistLook {
    /// Look that will be changed
    pub look: u16,
    /// Possible options to select from
    pub options: Vec<StylistOption>,
}

/// Stylist database (mirrors `STYLIST_DB`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StylistDatabase {
    /// Looks, keyed by look ID
    looks: HashMap<u16, StylistLook>,
}

impl Default for StylistDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl StylistDatabase {
    /// Create a new empty Stylist database.
    pub fn new() -> Self {
        Self { looks: HashMap::new() }
    }

    /// Register a stylist look.
    pub fn register_look(&mut self, look: StylistLook) -> bool {
        let id = look.look;
        if self.looks.contains_key(&id) {
            return false;
        }
        debug!("Registered stylist look {}", id);
        self.looks.insert(id, look);
        true
    }

    /// Get a stylist look by ID.
    pub fn get_look(&self, look_id: u16) -> Option<&StylistLook> {
        self.looks.get(&look_id)
    }

    /// Find an option within a look by index.
    pub fn find_option(&self, look_id: u16, option_index: u16) -> Option<&StylistOption> {
        let look = self.looks.get(&look_id)?;
        look.options.iter().find(|o| o.index == option_index)
    }

    /// Apply a stylist option.
    pub fn apply(
        &self,
        look_id: u16,
        option_index: u16,
        is_doram: bool,
        zeny_balance: u32,
        has_required_item: bool,
        has_required_item_box: bool,
    ) -> StylistResult {
        let option = match self.find_option(look_id, option_index) {
            Some(o) => o,
            None => {
                return StylistResult {
                    success: false,
                    look_applied: 0,
                    option_index: 0,
                    zeny_spent: 0,
                };
            }
        };

        let costs = if is_doram {
            &option.costs_doram
        } else {
            &option.costs_human
        };

        if zeny_balance < costs.price {
            return StylistResult {
                success: false,
                look_applied: 0,
                option_index: 0,
                zeny_spent: 0,
            };
        }

        if costs.required_item > 0 && !has_required_item {
            return StylistResult {
                success: false,
                look_applied: 0,
                option_index: 0,
                zeny_spent: 0,
            };
        }

        if costs.required_item_box > 0 && !has_required_item_box {
            return StylistResult {
                success: false,
                look_applied: 0,
                option_index: 0,
                zeny_spent: 0,
            };
        }

        StylistResult {
            success: true,
            look_applied: look_id,
            option_index,
            zeny_spent: costs.price,
        }
    }

    /// Number of registered looks.
    pub fn look_count(&self) -> usize {
        self.looks.len()
    }

    /// Clear all looks (e.g. on DB reload).
    pub fn clear_all(&mut self) {
        self.looks.clear();
        debug!("Cleared all stylist looks");
    }
}

/// Result of a stylist application.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StylistResult {
    /// Whether the stylist change succeeded
    pub success: bool,
    /// Look applied
    pub look_applied: u16,
    /// Option index applied
    pub option_index: u16,
    /// Zeny spent
    pub zeny_spent: u32,
}

// ============================================================================
// Barter (placeholder — not present in rathena-ref for this packetver)
// ============================================================================

/// Barter trade result (placeholder for future implementation).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BarterResult {
    /// Whether the barter succeeded
    pub success: bool,
    /// Items offered by party A
    pub items_offered_a: Vec<(ItemId, u16)>,
    /// Items offered by party B
    pub items_offered_b: Vec<(ItemId, u16)>,
    /// Zeny offered by party A
    pub zeny_offered_a: u32,
    /// Zeny offered by party B
    pub zeny_offered_b: u32,
}

// ============================================================================
// MarketplaceController — aggregates all marketplace subsystems
// ============================================================================

/// Marketplace controller — manages Trade, Vending, BuyingStore, CashShop,
/// Barter and Stylist subsystems.
pub struct MarketplaceController {
    /// Trade controller
    trade: TradeController,
    /// Vending controller
    vending: VendingController,
    /// BuyingStore controller
    buying_store: BuyingStoreController,
    /// CashShop controller
    cash_shop: CashShopController,
    /// Stylist database
    stylist: StylistDatabase,
}

impl Default for MarketplaceController {
    fn default() -> Self {
        Self::new()
    }
}

impl MarketplaceController {
    /// Create a new empty Marketplace controller.
    pub fn new() -> Self {
        Self {
            trade: TradeController::new(),
            vending: VendingController::new(),
            buying_store: BuyingStoreController::new(),
            cash_shop: CashShopController::new(),
            stylist: StylistDatabase::new(),
        }
    }

    // --- Trade -----------------------------------------------------------

    /// Request a trade session.
    pub fn request_trade(&mut self, char_id: u32, partner_char_id: u32) -> TradeResponse {
        self.trade.request_trade(char_id, partner_char_id)
    }

    /// Get a trade session by character ID.
    pub fn get_trade_session(&self, char_id: u32) -> Option<&TradeSession> {
        self.trade.get_session(char_id)
    }

    /// Get a mutable trade session by character ID.
    pub fn get_trade_session_mut(&mut self, char_id: u32) -> Option<&mut TradeSession> {
        self.trade.get_session_mut(char_id)
    }

    /// Cancel a trade session.
    pub fn cancel_trade(&mut self, char_id: u32) -> bool {
        self.trade.cancel_trade(char_id)
    }

    /// Commit a trade session.
    pub fn commit_trade(&mut self, char_id: u32) -> TradeResult {
        self.trade.commit_trade(char_id)
    }

    /// Number of active trade sessions.
    pub fn trade_session_count(&self) -> usize {
        self.trade.session_count()
    }

    /// Bricht alle offenen Trade-Sessions ab (Graceful-Shutdown Phase AbortTransactions).
    /// Gibt die Anzahl der abgebrochenen Sessions zurueck.
    pub fn abort_all_trades(&mut self) -> usize {
        let count = self.trade.session_count();
        self.trade.clear_all();
        count
    }

    // --- Vending ---------------------------------------------------------

    /// Open a vending shop.
    pub fn open_vending_shop(&mut self, char_id: u32, title: String) -> bool {
        self.vending.open_shop(char_id, title)
    }

    /// Close a vending shop.
    pub fn close_vending_shop(&mut self, char_id: u32) -> bool {
        self.vending.close_shop(char_id)
    }

    /// Get a vending shop.
    pub fn get_vending_shop(&self, char_id: u32) -> Option<&VendingShop> {
        self.vending.get_shop(char_id)
    }

    /// Get a mutable vending shop.
    pub fn get_vending_shop_mut(&mut self, char_id: u32) -> Option<&mut VendingShop> {
        self.vending.get_shop_mut(char_id)
    }

    /// Find any open vending shop (excluding the given character).
    /// Returns (vendor_char_id, shop_title) if found.
    pub fn find_open_vending_shop(&self, exclude_char_id: u32) -> Option<(u32, String)> {
        self.vending.find_open_shop(exclude_char_id)
    }

    /// Purchase from a vending shop.
    pub fn purchase_from_vending(
        &self,
        vendor_char_id: u32,
        item_index: usize,
        amount: u16,
        buyer_zeny: u32,
    ) -> VendingResult {
        self.vending.purchase(vendor_char_id, item_index, amount, buyer_zeny)
    }

    /// Number of vending shops.
    pub fn vending_shop_count(&self) -> usize {
        self.vending.shop_count()
    }

    // --- BuyingStore -----------------------------------------------------

    /// Create a buying store.
    pub fn create_buying_store(&mut self, char_id: u32, zenylimit: i32) -> bool {
        self.buying_store.create_store(char_id, zenylimit)
    }

    /// Close a buying store.
    pub fn close_buying_store(&mut self, char_id: u32) -> bool {
        self.buying_store.close_store(char_id)
    }

    /// Get a buying store.
    pub fn get_buying_store(&self, char_id: u32) -> Option<&BuyingStore> {
        self.buying_store.get_store(char_id)
    }

    /// Get a mutable buying store.
    pub fn get_buying_store_mut(&mut self, char_id: u32) -> Option<&mut BuyingStore> {
        self.buying_store.get_store_mut(char_id)
    }

    /// Find a buying store that has a specific wanted item index.
    /// Returns (buyer_char_id, price_per_item) if found.
    pub fn find_buying_store_with_wanted(&self, wanted_index: usize) -> Option<(u32, i32)> {
        self.buying_store.find_store_with_wanted(wanted_index)
    }

    /// Add a wanted item to a buying store.
    pub fn add_buying_store_wanted_item(&mut self, char_id: u32, price: i32, amount: u16, nameid: ItemId) -> bool {
        self.buying_store.add_wanted_item(char_id, price, amount, nameid)
    }

    /// Register an autotrader.
    pub fn register_autotrader(&mut self, trader: Autotrader) -> bool {
        self.buying_store.register_autotrader(trader)
    }

    /// Get an autotrader.
    pub fn get_autotrader(&self, id: u32) -> Option<&Autotrader> {
        self.buying_store.get_autotrader(id)
    }

    /// Sell to a buying store.
    pub fn sell_to_buying_store(
        &self,
        buyer_char_id: u32,
        wanted_index: usize,
        amount: u16,
        seller_zeny: u32,
    ) -> BuyingStoreResult {
        self.buying_store
            .sell_to_buying_store(buyer_char_id, wanted_index, amount, seller_zeny)
    }

    /// Number of buying stores.
    pub fn buying_store_count(&self) -> usize {
        self.buying_store.store_count()
    }

    /// Number of autotraders.
    pub fn autotrader_count(&self) -> usize {
        self.buying_store.autotrader_count()
    }

    // --- CashShop --------------------------------------------------------

    /// Register a cash shop tab.
    pub fn register_cash_shop_tab(&mut self, tab: CashItemTab) -> bool {
        self.cash_shop.register_tab(tab)
    }

    /// Get a cash shop tab.
    pub fn get_cash_shop_tab(&self, tab_id: u16) -> Option<&CashItemTab> {
        self.cash_shop.get_tab(tab_id)
    }

    /// Find an item in a cash shop tab.
    pub fn find_cash_shop_item(&self, tab_id: u16, nameid: ItemId) -> Option<&CashItem> {
        self.cash_shop.find_item_in_tab(tab_id, nameid)
    }

    /// Purchase from the cash shop.
    pub fn purchase_from_cash_shop(
        &self,
        tab_id: u16,
        nameid: ItemId,
        amount: u16,
        cash_balance: u32,
    ) -> CashShopResult {
        self.cash_shop.purchase(tab_id, nameid, amount, cash_balance)
    }

    /// Number of cash shop tabs.
    pub fn cash_shop_tab_count(&self) -> usize {
        self.cash_shop.tab_count()
    }

    // --- Stylist ---------------------------------------------------------

    /// Register a stylist look.
    pub fn register_stylist_look(&mut self, look: StylistLook) -> bool {
        self.stylist.register_look(look)
    }

    /// Get a stylist look.
    pub fn get_stylist_look(&self, look_id: u16) -> Option<&StylistLook> {
        self.stylist.get_look(look_id)
    }

    /// Apply a stylist option.
    pub fn apply_stylist(
        &self,
        look_id: u16,
        option_index: u16,
        is_doram: bool,
        zeny_balance: u32,
        has_required_item: bool,
        has_required_item_box: bool,
    ) -> StylistResult {
        self.stylist.apply(
            look_id,
            option_index,
            is_doram,
            zeny_balance,
            has_required_item,
            has_required_item_box,
        )
    }

    /// Number of stylist looks.
    pub fn stylist_look_count(&self) -> usize {
        self.stylist.look_count()
    }

    // --- Barter ----------------------------------------------------------

    /// Execute a barter trade (placeholder).
    pub fn execute_barter(
        &self,
        items_a: Vec<(ItemId, u16)>,
        items_b: Vec<(ItemId, u16)>,
        zeny_a: u32,
        zeny_b: u32,
    ) -> BarterResult {
        BarterResult {
            success: true,
            items_offered_a: items_a,
            items_offered_b: items_b,
            zeny_offered_a: zeny_a,
            zeny_offered_b: zeny_b,
        }
    }

    // --- Clear -----------------------------------------------------------

    /// Clear all marketplace data (e.g. on map unload / DB reload).
    pub fn clear_all(&mut self) {
        self.trade.clear_all();
        self.vending.clear_all();
        self.buying_store.clear_all();
        self.cash_shop.clear_all();
        self.stylist.clear_all();
        debug!("Cleared all marketplace data");
    }
}
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_fun_call,
    clippy::panic,
    clippy::indexing_slicing,
    unused_imports
)]
mod tests {
    use super::*;

    // -----------------------------------------------------------------------
    // Trade tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_trade_request_and_session() {
        let mut controller = TradeController::new();
        let response = controller.request_trade(1, 2);
        assert_eq!(response, TradeResponse::Accept);

        let session = controller.get_session(1).unwrap();
        assert_eq!(session.partner_char_id, 2);
        assert!(!session.local_confirmed);
        assert!(!session.partner_confirmed);
        assert!(!session.both_confirmed());
    }

    #[test]
    fn test_trade_busy_if_already_in_session() {
        let mut controller = TradeController::new();
        controller.request_trade(1, 2);
        let response = controller.request_trade(1, 3);
        assert_eq!(response, TradeResponse::Busy);
    }

    #[test]
    fn test_trade_add_offered_item() {
        let mut controller = TradeController::new();
        controller.request_trade(1, 2);
        let session = controller.get_session_mut(1).unwrap();
        session.add_offered_item(5, 10);
        session.set_offered_zeny(1000);
        session.set_local_confirmed(true);
        session.set_partner_confirmed(true);

        let session = controller.get_session(1).unwrap();
        assert_eq!(session.offered_items.len(), 1);
        assert_eq!(session.offered_items[0].index, 5);
        assert_eq!(session.offered_items[0].amount, 10);
        assert_eq!(session.offered_zeny, 1000);
        assert!(session.both_confirmed());
    }

    #[test]
    fn test_trade_commit_requires_both_confirmed() {
        let mut controller = TradeController::new();
        controller.request_trade(1, 2);
        let session = controller.get_session_mut(1).unwrap();
        session.set_local_confirmed(true);
        // partner not confirmed

        let result = controller.commit_trade(1);
        assert!(!result.success);
        assert_eq!(result.response, TradeResponse::Failed);
    }

    #[test]
    fn test_trade_commit_success() {
        let mut controller = TradeController::new();
        controller.request_trade(1, 2);
        let session = controller.get_session_mut(1).unwrap();
        session.add_offered_item(5, 10);
        session.set_offered_zeny(1000);
        session.set_local_confirmed(true);
        session.set_partner_confirmed(true);

        let result = controller.commit_trade(1);
        assert!(result.success);
        assert_eq!(result.response, TradeResponse::Accept);
        assert_eq!(result.zeny_transferred, 1000);
        assert_eq!(result.items_traded.len(), 1);
        assert_eq!(result.items_traded[0], (ItemId(5), 10));
    }

    #[test]
    fn test_trade_cancel() {
        let mut controller = TradeController::new();
        controller.request_trade(1, 2);
        assert!(controller.cancel_trade(1));
        assert!(controller.get_session(1).is_none());
        assert!(!controller.cancel_trade(1)); // already cancelled
    }

    #[test]
    fn test_trade_session_count() {
        let mut controller = TradeController::new();
        assert_eq!(controller.session_count(), 0);
        controller.request_trade(1, 2);
        assert_eq!(controller.session_count(), 1);
        controller.request_trade(3, 4);
        assert_eq!(controller.session_count(), 2);
    }

    // -----------------------------------------------------------------------
    // Vending tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_vending_open_and_purchase() {
        let mut controller = VendingController::new();
        assert!(controller.open_shop(1, "Test Shop".to_string()));

        let shop = controller.get_shop(1).unwrap();
        assert!(shop.open);
        assert_eq!(shop.title, "Test Shop");

        // Add an item
        let shop = controller.get_shop_mut(1).unwrap();
        shop.add_item(5, 10, 100); // index 5, amount 10, value 100

        // Purchase
        let result = controller.purchase(1, 0, 2, 500);
        assert!(result.success);
        assert_eq!(result.item_sold, Some(ItemId(5)));
        assert_eq!(result.amount_sold, 2);
        assert_eq!(result.zeny_earned, 200); // 100 * 2
    }

    #[test]
    fn test_vending_purchase_insufficient_zeny() {
        let mut controller = VendingController::new();
        controller.open_shop(1, "Shop".to_string());
        let shop = controller.get_shop_mut(1).unwrap();
        shop.add_item(5, 10, 100);

        // Not enough zeny (50 < 200)
        let result = controller.purchase(1, 0, 2, 50);
        assert!(!result.success);
    }

    #[test]
    fn test_vending_purchase_invalid_index() {
        let mut controller = VendingController::new();
        controller.open_shop(1, "Shop".to_string());

        let result = controller.purchase(1, 0, 1, 1000);
        assert!(!result.success);
    }

    #[test]
    fn test_vending_close_and_remove() {
        let mut controller = VendingController::new();
        controller.open_shop(1, "Shop".to_string());
        assert!(controller.close_shop(1));
        assert!(controller.remove_shop(1));
        assert!(controller.get_shop(1).is_none());
    }

    #[test]
    fn test_vending_shop_count() {
        let mut controller = VendingController::new();
        assert_eq!(controller.shop_count(), 0);
        controller.open_shop(1, "Shop 1".to_string());
        controller.open_shop(2, "Shop 2".to_string());
        assert_eq!(controller.shop_count(), 2);
    }

    #[test]
    fn test_vending_open_duplicate_fails() {
        let mut controller = VendingController::new();
        assert!(controller.open_shop(1, "Shop".to_string()));
        assert!(!controller.open_shop(1, "Shop 2".to_string()));
    }

    // -----------------------------------------------------------------------
    // BuyingStore tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_buying_store_create_and_add_item() {
        let mut controller = BuyingStoreController::new();
        assert!(controller.create_store(1, 50000));

        let store = controller.get_store(1).unwrap();
        assert_eq!(store.zenylimit, 50000);
        assert_eq!(store.slots, 0);

        assert!(controller.add_wanted_item(1, 100, 5, ItemId(1002)));
        let store = controller.get_store(1).unwrap();
        assert_eq!(store.slots, 1);
        assert_eq!(store.items.len(), 1);
        assert_eq!(store.items[0].price, 100);
        assert_eq!(store.items[0].amount, 5);
        assert_eq!(store.items[0].nameid, ItemId(1002));
    }

    #[test]
    fn test_buying_store_max_slots() {
        let mut controller = BuyingStoreController::new();
        controller.create_store(1, 50000);

        // MAX_BUYINGSTORE_SLOTS = 5
        for i in 0..5i32 {
            assert!(
                controller.add_wanted_item(1, 100 + i, 1, ItemId((1000 + i).try_into().unwrap())),
                "slot {} should succeed",
                i
            );
        }
        assert!(!controller.add_wanted_item(1, 100, 1, ItemId(9999))); // 6th slot should fail
    }

    #[test]
    fn test_buying_store_sell_success() {
        let mut controller = BuyingStoreController::new();
        controller.create_store(1, 50000);
        controller.add_wanted_item(1, 100, 5, ItemId(1002));

        // Seller has enough zeny
        let result = controller.sell_to_buying_store(1, 0, 2, 1000);
        assert!(result.success);
        assert_eq!(result.item_bought, Some(ItemId(1002)));
        assert_eq!(result.amount_bought, 2);
        assert_eq!(result.zeny_spent, 200); // 100 * 2
    }

    #[test]
    fn test_buying_store_sell_insufficient_zenylimit() {
        let mut controller = BuyingStoreController::new();
        controller.create_store(1, 100); // low limit
        controller.add_wanted_item(1, 1000, 5, ItemId(1002));

        let result = controller.sell_to_buying_store(1, 0, 1, 10000);
        assert!(!result.success);
    }

    #[test]
    fn test_buying_store_sell_invalid_index() {
        let mut controller = BuyingStoreController::new();
        controller.create_store(1, 50000);

        let result = controller.sell_to_buying_store(1, 0, 1, 1000);
        assert!(!result.success);
    }

    #[test]
    fn test_autotrader_register() {
        let mut controller = BuyingStoreController::new();
        let trader = Autotrader {
            id: 1,
            account_id: 10,
            char_id: 1,
            map: 0,
            x: 100,
            y: 100,
            sex: 0,
            dir: 0,
            head_dir: 0,
            sit: 0,
            title: "Test Shop".to_string(),
            limit: 50000,
            count: 1,
            entries: vec![],
            has_session: true,
        };
        assert!(controller.register_autotrader(trader));
        assert!(!controller.register_autotrader(Autotrader {
            id: 1,
            ..Default::default()
        })); // duplicate ID

        let retrieved = controller.get_autotrader(1).unwrap();
        assert_eq!(retrieved.title, "Test Shop");
    }

    #[test]
    fn test_buying_store_count() {
        let mut controller = BuyingStoreController::new();
        assert_eq!(controller.store_count(), 0);
        assert_eq!(controller.autotrader_count(), 0);

        controller.create_store(1, 50000);
        assert_eq!(controller.store_count(), 1);
    }

    // -----------------------------------------------------------------------
    // CashShop tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_cash_shop_tab_from_u16() {
        assert_eq!(CashShopTab::from_u16(0), Some(CashShopTab::New));
        assert_eq!(CashShopTab::from_u16(4), Some(CashShopTab::Permanent));
        assert_eq!(CashShopTab::from_u16(8), Some(CashShopTab::Sale));
        assert_eq!(CashShopTab::from_u16(99), None);
    }

    #[test]
    fn test_cash_shop_register_and_purchase() {
        let mut controller = CashShopController::new();

        let tab = CashItemTab {
            tab: CashShopTab::Consumables,
            items: vec![CashItem {
                nameid: ItemId(501),
                price: 100,
            }],
        };
        assert!(controller.register_tab(tab));

        let result = controller.purchase(CashShopTab::Consumables.as_u16(), ItemId(501), 2, 1000);
        assert!(result.success);
        assert_eq!(result.buy_result, CashShopBuyResult::Success);
        assert_eq!(result.item_purchased, Some(ItemId(501)));
        assert_eq!(result.cash_spent, 200); // 100 * 2
    }

    #[test]
    fn test_cash_shop_purchase_insufficient_cash() {
        let mut controller = CashShopController::new();
        let tab = CashItemTab {
            tab: CashShopTab::Consumables,
            items: vec![CashItem {
                nameid: ItemId(501),
                price: 100,
            }],
        };
        controller.register_tab(tab);

        // Not enough cash (50 < 200)
        let result = controller.purchase(CashShopTab::Consumables.as_u16(), ItemId(501), 2, 50);
        assert!(!result.success);
        assert_eq!(result.buy_result, CashShopBuyResult::ErrorShorttageCash);
    }

    #[test]
    fn test_cash_shop_purchase_unknown_item() {
        let mut controller = CashShopController::new();
        let tab = CashItemTab {
            tab: CashShopTab::Consumables,
            items: vec![CashItem {
                nameid: ItemId(501),
                price: 100,
            }],
        };
        controller.register_tab(tab);

        let result = controller.purchase(CashShopTab::Consumables.as_u16(), ItemId(9999), 1, 1000);
        assert!(!result.success);
        assert_eq!(result.buy_result, CashShopBuyResult::ErrorUnknownItem);
    }

    #[test]
    fn test_cash_shop_tab_count() {
        let mut controller = CashShopController::new();
        assert_eq!(controller.tab_count(), 0);

        let tab = CashItemTab {
            tab: CashShopTab::New,
            items: vec![],
        };
        controller.register_tab(tab.clone());
        assert_eq!(controller.tab_count(), 1);

        assert!(!controller.register_tab(tab)); // duplicate
        assert_eq!(controller.tab_count(), 1);
    }

    #[test]
    fn test_cash_shop_find_item() {
        let mut controller = CashShopController::new();
        let tab = CashItemTab {
            tab: CashShopTab::Hot,
            items: vec![CashItem {
                nameid: ItemId(501),
                price: 100,
            }],
        };
        controller.register_tab(tab);

        let item = controller.find_item_in_tab(1, ItemId(501));
        assert!(item.is_some());
        assert_eq!(item.unwrap().price, 100);

        let missing = controller.find_item_in_tab(1, ItemId(9999));
        assert!(missing.is_none());
    }

    // -----------------------------------------------------------------------
    // Stylist tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_stylist_register_and_apply() {
        let mut controller = MarketplaceController::new();

        let look = StylistLook {
            look: 1,
            options: vec![StylistOption {
                index: 0,
                value: 100,
                costs_human: StylistCosts {
                    price: 500,
                    required_item: 0,
                    required_item_box: 0,
                },
                costs_doram: StylistCosts {
                    price: 500,
                    required_item: 0,
                    required_item_box: 0,
                },
            }],
        };
        assert!(controller.register_stylist_look(look));

        let result = controller.apply_stylist(1, 0, false, 1000, true, true);
        assert!(result.success);
        assert_eq!(result.look_applied, 1);
        assert_eq!(result.option_index, 0);
        assert_eq!(result.zeny_spent, 500);
    }

    #[test]
    fn test_stylist_apply_insufficient_zeny() {
        let mut controller = MarketplaceController::new();

        let look = StylistLook {
            look: 1,
            options: vec![StylistOption {
                index: 0,
                value: 100,
                costs_human: StylistCosts {
                    price: 500,
                    required_item: 0,
                    required_item_box: 0,
                },
                costs_doram: StylistCosts {
                    price: 500,
                    required_item: 0,
                    required_item_box: 0,
                },
            }],
        };
        controller.register_stylist_look(look);

        // Not enough zeny (100 < 500)
        let result = controller.apply_stylist(1, 0, false, 100, true, true);
        assert!(!result.success);
    }

    #[test]
    fn test_stylist_apply_missing_required_item() {
        let mut controller = MarketplaceController::new();

        let look = StylistLook {
            look: 1,
            options: vec![StylistOption {
                index: 0,
                value: 100,
                costs_human: StylistCosts {
                    price: 500,
                    required_item: 1002,
                    required_item_box: 0,
                },
                costs_doram: StylistCosts {
                    price: 500,
                    required_item: 0,
                    required_item_box: 0,
                },
            }],
        };
        controller.register_stylist_look(look);

        // Missing required item
        let result = controller.apply_stylist(1, 0, false, 1000, false, true);
        assert!(!result.success);
    }

    #[test]
    fn test_stylist_apply_unknown_option() {
        let mut controller = MarketplaceController::new();

        let look = StylistLook {
            look: 1,
            options: vec![StylistOption {
                index: 0,
                value: 100,
                costs_human: StylistCosts::default(),
                costs_doram: StylistCosts::default(),
            }],
        };
        controller.register_stylist_look(look);

        let result = controller.apply_stylist(1, 99, false, 1000, true, true);
        assert!(!result.success);
    }

    #[test]
    fn test_stylist_look_count() {
        let mut controller = MarketplaceController::new();
        assert_eq!(controller.stylist_look_count(), 0);

        let look = StylistLook {
            look: 1,
            options: vec![],
        };
        controller.register_stylist_look(look.clone());
        assert_eq!(controller.stylist_look_count(), 1);

        assert!(!controller.register_stylist_look(look)); // duplicate
        assert_eq!(controller.stylist_look_count(), 1);
    }

    // -----------------------------------------------------------------------
    // Barter tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_barter_execute() {
        let controller = MarketplaceController::new();

        let result = controller.execute_barter(
            vec![(ItemId(1002), 5), (ItemId(984), 1)],
            vec![(ItemId(501), 10)],
            1000,
            500,
        );
        assert!(result.success);
        assert_eq!(result.items_offered_a.len(), 2);
        assert_eq!(result.items_offered_b.len(), 1);
        assert_eq!(result.zeny_offered_a, 1000);
        assert_eq!(result.zeny_offered_b, 500);
    }

    // -----------------------------------------------------------------------
    // MarketplaceController integration tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_marketplace_clear_all() {
        let mut controller = MarketplaceController::new();

        controller.request_trade(1, 2);
        controller.open_vending_shop(1, "Shop".to_string());
        controller.create_buying_store(1, 50000);

        let tab = CashItemTab {
            tab: CashShopTab::New,
            items: vec![],
        };
        controller.register_cash_shop_tab(tab);

        let look = StylistLook {
            look: 1,
            options: vec![],
        };
        controller.register_stylist_look(look);

        assert_eq!(controller.trade_session_count(), 1);
        assert_eq!(controller.vending_shop_count(), 1);
        assert_eq!(controller.buying_store_count(), 1);
        assert_eq!(controller.cash_shop_tab_count(), 1);
        assert_eq!(controller.stylist_look_count(), 1);

        controller.clear_all();

        assert_eq!(controller.trade_session_count(), 0);
        assert_eq!(controller.vending_shop_count(), 0);
        assert_eq!(controller.buying_store_count(), 0);
        assert_eq!(controller.cash_shop_tab_count(), 0);
        assert_eq!(controller.stylist_look_count(), 0);
    }

    #[test]
    fn test_marketplace_default_is_empty() {
        let controller = MarketplaceController::default();
        assert_eq!(controller.trade_session_count(), 0);
        assert_eq!(controller.vending_shop_count(), 0);
        assert_eq!(controller.buying_store_count(), 0);
        assert_eq!(controller.cash_shop_tab_count(), 0);
        assert_eq!(controller.stylist_look_count(), 0);
    }

    // -----------------------------------------------------------------------
    // Serialization tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_trade_result_serialization() {
        let result = TradeResult {
            success: true,
            response: TradeResponse::Accept,
            zeny_transferred: 1000,
            items_traded: vec![(ItemId(5), 10)],
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: TradeResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.zeny_transferred, 1000);
    }

    #[test]
    fn test_vending_result_serialization() {
        let result = VendingResult {
            success: true,
            item_sold: Some(ItemId(5)),
            amount_sold: 2,
            zeny_earned: 200,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: VendingResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.item_sold, Some(ItemId(5)));
    }

    #[test]
    fn test_cash_shop_result_serialization() {
        let result = CashShopResult {
            success: true,
            buy_result: CashShopBuyResult::Success,
            item_purchased: Some(ItemId(501)),
            cash_spent: 200,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: CashShopResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.cash_spent, 200);
    }

    #[test]
    fn test_stylist_result_serialization() {
        let result = StylistResult {
            success: true,
            look_applied: 1,
            option_index: 0,
            zeny_spent: 500,
        };
        let json = serde_json::to_string(&result).unwrap();
        let deserialized: StylistResult = serde_json::from_str(&json).unwrap();
        assert!(deserialized.success);
        assert_eq!(deserialized.look_applied, 1);
    }
}
