use crate::storage_types::{AllowanceDataKey, AllowanceValue, DataKey};
use soroban_sdk::{Address, Env};

/// Returns the stored allowance, or a zero allowance when none exists.
///
/// The expiration ledger is not checked here, so an expired entry can still
/// report its old amount until it is spent, replaced or evicted.
pub fn read_allowance(e: &Env, from: Address, spender: Address) -> AllowanceValue {
    let key = DataKey::Allowance(AllowanceDataKey { from, spender });
    match e.storage().temporary().get::<_, AllowanceValue>(&key) {
        Some(allowance) => allowance,
        None => AllowanceValue {
            amount: 0,
            expiration_ledger: 0,
        },
    }
}

/// Stores an allowance. An amount of zero or less removes the entry, so later
/// reads return zero.
pub fn write_allowance(
    e: &Env,
    from: Address,
    spender: Address,
    amount: i128,
    expiration_ledger: u32,
) {
    let key = DataKey::Allowance(AllowanceDataKey { from, spender });
    let allowance = AllowanceValue {
        amount,
        expiration_ledger,
    };

    if amount > 0 {
        e.storage().temporary().set(&key, &allowance);
        // In newer Soroban versions, we might need to extend TTL, but for this basic logic we just set it.
        // Assuming standard bump logic handles it or it's manual.
    } else {
        e.storage().temporary().remove(&key);
    }
}

/// Deducts `amount` from the allowance.
///
/// `expiration_ledger` is inclusive: spending works on that ledger and panics
/// with "allowance expired" on any later one. Panics with "insufficient
/// allowance" when `amount` is larger than what is left.
pub fn spend_allowance(e: &Env, from: Address, spender: Address, amount: i128) {
    let allowance = read_allowance(e, from.clone(), spender.clone());
    if allowance.amount < amount {
        panic!("insufficient allowance");
    }
    if allowance.expiration_ledger < e.ledger().sequence() {
        panic!("allowance expired");
    }
    write_allowance(
        e,
        from,
        spender,
        allowance.amount - amount,
        allowance.expiration_ledger,
    );
}
