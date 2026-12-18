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

#[cfg(test)]
mod tests {
    use crate::contract::{Token, TokenClient};
    use soroban_sdk::{testutils::{Address as _, Ledger}, Address, Env, String};

    #[test]
    fn allowance_limits_expiry_and_cleanup() {
        let env = Env::default();
        env.mock_all_auths();
        let client = TokenClient::new(&env, &env.register(Token, ()));
        let [admin, owner, spender, to] = [(); 4].map(|_| Address::generate(&env));
        client.initialize(&admin, &7, &String::from_str(&env, "Test"), &String::from_str(&env, "T"));
        client.mint(&owner, &1000);
        client.approve(&owner, &spender, &100, &10);
        // Spending more than approved fails and moves nothing.
        assert!(client.try_transfer_from(&spender, &owner, &to, &101).is_err());
        assert_eq!((client.balance(&owner), client.balance(&to)), (1000, 0));
        // The expiration ledger itself is still valid; the next one is not.
        env.ledger().set_sequence_number(10);
        client.transfer_from(&spender, &owner, &to, &40);
        env.ledger().set_sequence_number(11);
        assert!(client.try_transfer_from(&spender, &owner, &to, &1).is_err());
        assert_eq!(client.balance(&to), 40);
        // Approving zero clears what was left.
        client.approve(&owner, &spender, &0, &20);
        assert_eq!(client.allowance(&owner, &spender), 0);
    }
}
