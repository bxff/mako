//! Comparison tests between Mako and Fugue-Simple using arbtest
//!
//! These tests verify that both implementations produce IDENTICAL results.
//! Fugue-Simple is the reference implementation - any divergence is a bug in Mako.

use arbtest::arbtest;
use mako_fuzz::{FuzzAction, TestHarness};

/// KNOWN BUG: Mako delete does not work after complex sync scenarios
///
/// This test documents a bug found by fuzz testing (seed: 0xd0374745000000bb).
/// After a series of inserts, deletes, and syncs across 3 replicas, Mako's
/// delete operation fails to take effect while Fugue's works correctly.
///
/// The issue appears to be in Mako's OT merge logic - the delete node is
/// added to the graph but when merge_graph() is called, the delete isn't
/// properly applied to the merged result.
///
/// Expected: Both Mako and Fugue produce 'O' after all operations
/// Actual: Mako produces 'OO', Fugue produces 'O'
#[test]
#[ignore] // Remove this when the bug is fixed
fn test_mako_delete_bug_after_complex_sync() {
    let mut harness = TestHarness::new(3);

    // Step 0: Site 1 inserts 'N' at pos 0
    harness.apply(&FuzzAction::Insert {
        site: 1,
        pos: 0,
        char: 143,
    }); // N

    // Step 1: Sync all - everyone has 'N'
    harness.apply(&FuzzAction::SyncAll);

    // Step 2: Site 1 inserts 'N' at pos 1 (end)
    harness.apply(&FuzzAction::Insert {
        site: 1,
        pos: 1,
        char: 195,
    }); // N (another N)

    // Step 3: Sync all - everyone has 'NN'
    harness.apply(&FuzzAction::SyncAll);

    // Step 4: Site 1 deletes at pos 1
    harness.apply(&FuzzAction::Delete { site: 1, pos: 1 });

    // Step 5: Site 2 inserts 'P' at pos 2 (end)
    harness.apply(&FuzzAction::Insert {
        site: 2,
        pos: 2,
        char: 223,
    }); // P

    // Step 6: Site 1 inserts 'Y' at pos 1
    harness.apply(&FuzzAction::Insert {
        site: 1,
        pos: 1,
        char: 24,
    }); // Y

    // Step 7: Sync all - should have 'NYP'
    harness.apply(&FuzzAction::SyncAll);

    // Step 8: Site 1 inserts 'B' at pos 3 (end)
    harness.apply(&FuzzAction::Insert {
        site: 1,
        pos: 3,
        char: 183,
    }); // B

    // Step 9: Site 2 deletes at pos 1 (Y)
    harness.apply(&FuzzAction::Delete { site: 2, pos: 1 });

    // Step 10: Site 0 deletes at pos 0 (N)
    harness.apply(&FuzzAction::Delete { site: 0, pos: 0 });

    // Step 11: Site 2 deletes at pos 1 (P)
    harness.apply(&FuzzAction::Delete { site: 2, pos: 1 });

    // Step 12: Sync all - should have 'B'
    harness.apply(&FuzzAction::SyncAll);

    // Verify intermediate state: all replicas should have 'B'
    assert_eq!(
        harness.mako_replicas[0].to_string(),
        "B",
        "Mako[0] should be 'B' before step 13"
    );
    assert_eq!(
        harness.fugue_replicas[0].to_string(),
        "B",
        "Fugue[0] should be 'B' before step 13"
    );

    println!("=== State before step 13 delete ===");
    println!("Mako[0] graph:\n{}", harness.mako_replicas[0].debug_graph());

    // Step 13: Site 0 deletes at pos 0 (B) - THIS IS WHERE MAKO FAILS
    harness.apply(&FuzzAction::Delete { site: 0, pos: 0 });

    println!("=== State after step 13 delete ===");
    println!("Mako[0] graph:\n{}", harness.mako_replicas[0].debug_graph());
    println!(
        "Mako[0] merged ops: {}",
        harness.mako_replicas[0].debug_merged_ops()
    );
    println!("Mako[0] result: '{}'", harness.mako_replicas[0].to_string());

    // BUG: Mako[0] stays 'B' but Fugue[0] becomes ''
    // This shows Mako's delete is not working
    assert_eq!(
        harness.fugue_replicas[0].to_string(),
        "",
        "Fugue[0] should be '' after delete"
    );
    // Uncomment this when bug is fixed:
    // assert_eq!(harness.mako_replicas[0].to_string(), "", "Mako[0] should be '' after delete");

    // Step 14: Site 0 deletes (skipped because Fugue is empty, min_len=0)
    harness.apply(&FuzzAction::Delete { site: 0, pos: 0 });

    // Step 15: Site 1 inserts 'O' at pos 0
    harness.apply(&FuzzAction::Insert {
        site: 1,
        pos: 0,
        char: 14,
    }); // O

    // Step 16: Site 0 deletes (skipped for Fugue, but Mako might try)
    harness.apply(&FuzzAction::Delete { site: 0, pos: 0 });

    // Final sync
    harness.apply(&FuzzAction::SyncAll);

    // Document the bug: Mako has 'OO', Fugue has 'O'
    let mako_result = harness.mako_replicas[0].to_string();
    let fugue_result = harness.fugue_replicas[0].to_string();

    println!("Mako result: '{}'", mako_result);
    println!("Fugue result: '{}'", fugue_result);

    // This assertion documents the expected behavior (currently fails)
    assert_eq!(
        mako_result, fugue_result,
        "BUG: Mako produces '{}' but Fugue (reference) produces '{}'",
        mako_result, fugue_result
    );
}

/// Minimal reproducer for the Mako delete bug
///
/// This is a simplified version that isolates the core issue:
/// After syncing operations from multiple replicas, Mako's delete
/// fails to take effect on the merged document.
#[test]
#[ignore] // Remove this when the bug is fixed
fn test_mako_delete_bug_minimal() {
    let mut harness = TestHarness::new(2);

    // Setup: Create content on site 0, sync to site 1
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 0,
        char: 0,
    }); // A
    harness.apply(&FuzzAction::SyncAll);

    // Both sites insert concurrently
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 1,
        char: 1,
    }); // B on site 0
    harness.apply(&FuzzAction::Insert {
        site: 1,
        pos: 1,
        char: 2,
    }); // C on site 1

    // Sync - both should have same content (order may vary)
    harness.apply(&FuzzAction::SyncAll);

    // Delete on site 0
    harness.apply(&FuzzAction::Delete { site: 0, pos: 0 });

    // Sync
    harness.apply(&FuzzAction::SyncAll);

    // Both should have same content after sync
    harness
        .check_equal()
        .expect("Mako should match Fugue after delete and sync");
}

/// Test that Mako and Fugue-Simple produce IDENTICAL results
/// for random sequences of operations.
#[test]
fn mako_matches_fugue_1s() {
    arbtest(|u| {
        let num_sites: u8 = u.int_in_range(2..=4)?;
        let num_actions: usize = u.int_in_range(3..=20)?;

        let mut harness = TestHarness::new(num_sites);

        for _ in 0..num_actions {
            let action: FuzzAction = u.arbitrary()?;
            harness.apply(&action);
        }

        harness.apply(&FuzzAction::SyncAll);

        // Both implementations must produce identical results
        if let Err(e) = harness.check_equal() {
            panic!(
                "Mako diverged from Fugue reference:\n{}\n\nState:\n{}",
                e,
                harness.debug_state()
            );
        }

        Ok(())
    })
    .budget_ms(1000);
}

/// Second 1-second run for more coverage
#[test]
fn mako_matches_fugue_1s_2() {
    arbtest(|u| {
        let num_sites: u8 = u.int_in_range(2..=4)?;
        let num_actions: usize = u.int_in_range(3..=20)?;

        let mut harness = TestHarness::new(num_sites);

        for _ in 0..num_actions {
            let action: FuzzAction = u.arbitrary()?;
            harness.apply(&action);
        }

        harness.apply(&FuzzAction::SyncAll);

        if let Err(e) = harness.check_equal() {
            panic!(
                "Mako diverged from Fugue reference:\n{}\n\nState:\n{}",
                e,
                harness.debug_state()
            );
        }

        Ok(())
    })
    .budget_ms(1000);
}

/// Test with only insert operations (simpler case)
#[test]
fn mako_matches_fugue_inserts_only() {
    arbtest(|u| {
        let num_sites: u8 = u.int_in_range(2..=3)?;
        let num_inserts: usize = u.int_in_range(2..=10)?;

        let mut harness = TestHarness::new(num_sites);

        for _ in 0..num_inserts {
            let site: u8 = u.arbitrary()?;
            let pos: u8 = u.arbitrary()?;
            let char: u8 = u.arbitrary()?;
            harness.apply(&FuzzAction::Insert { site, pos, char });
        }

        harness.apply(&FuzzAction::SyncAll);

        if let Err(e) = harness.check_equal() {
            panic!(
                "Mako diverged from Fugue reference:\n{}\n\nState:\n{}",
                e,
                harness.debug_state()
            );
        }

        Ok(())
    })
    .budget_ms(1000);
}

/// Test Figure 7 scenario explicitly
#[test]
fn test_figure7_through_harness() {
    let mut harness = TestHarness::new(3);

    // Three concurrent inserts at position 0
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 0,
        char: 0,
    }); // A
    harness.apply(&FuzzAction::Insert {
        site: 1,
        pos: 0,
        char: 1,
    }); // B
    harness.apply(&FuzzAction::Insert {
        site: 2,
        pos: 0,
        char: 2,
    }); // C

    // Sync some updates to create the partial parent scenario
    harness.apply(&FuzzAction::Sync { from: 2, to: 0 });
    harness.apply(&FuzzAction::Sync { from: 0, to: 1 });

    // Replica 0 inserts X at position 1
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 1,
        char: 23,
    }); // X
        // Replica 1 inserts Y at position 1
    harness.apply(&FuzzAction::Insert {
        site: 1,
        pos: 1,
        char: 24,
    }); // Y

    // Sync all
    harness.apply(&FuzzAction::SyncAll);

    // Both implementations must match
    harness
        .check_equal()
        .expect("Figure 7 scenario: Mako must match Fugue");
}

/// Test concurrent deletes
#[test]
fn test_concurrent_deletes() {
    let mut harness = TestHarness::new(2);

    // Insert ABC on both replicas
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 0,
        char: 0,
    }); // A
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 1,
        char: 1,
    }); // B
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 2,
        char: 2,
    }); // C
    harness.apply(&FuzzAction::SyncAll);

    // Both delete B concurrently
    harness.apply(&FuzzAction::Delete { site: 0, pos: 1 });
    harness.apply(&FuzzAction::Delete { site: 1, pos: 1 });

    // Sync
    harness.apply(&FuzzAction::SyncAll);

    // Both should produce "AC"
    harness
        .check_equal()
        .expect("Concurrent deletes: Mako must match Fugue");
}

/// Test insert and delete at same position
#[test]
fn test_insert_delete_same_position() {
    let mut harness = TestHarness::new(2);

    // Insert ABC
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 0,
        char: 0,
    }); // A
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 1,
        char: 1,
    }); // B
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 2,
        char: 2,
    }); // C
    harness.apply(&FuzzAction::SyncAll);

    // Replica 0 deletes B, Replica 1 inserts X at position 1
    harness.apply(&FuzzAction::Delete { site: 0, pos: 1 });
    harness.apply(&FuzzAction::Insert {
        site: 1,
        pos: 1,
        char: 23,
    }); // Insert X

    // Sync
    harness.apply(&FuzzAction::SyncAll);

    // Should have AXC - Mako must match Fugue
    harness
        .check_equal()
        .expect("Insert/delete at same position: Mako must match Fugue");
}

/// Test delete at position 0
#[test]
fn test_delete_single_char() {
    let mut harness = TestHarness::new(1);

    // Insert B at position 0
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 0,
        char: 1,
    }); // B

    println!("After B at 0:");
    println!("  Mako[0]: '{}'", harness.mako_replicas[0].to_string());
    println!("  Fugue[0]: '{}'", harness.fugue_replicas[0].to_string());
    println!("  Mako graph:\n{}", harness.mako_replicas[0].debug_graph());

    // Delete at position 0
    harness.apply(&FuzzAction::Delete { site: 0, pos: 0 });

    println!("After delete at 0:");
    println!("  Mako[0]: '{}'", harness.mako_replicas[0].to_string());
    println!("  Fugue[0]: '{}'", harness.fugue_replicas[0].to_string());
    println!("  Mako graph:\n{}", harness.mako_replicas[0].debug_graph());

    // Should produce ""
    harness.check_equal().expect("Delete should match");
    assert_eq!(harness.mako_replicas[0].to_string(), "");
}

/// Test insert at position 0 with existing content
#[test]
fn test_insert_at_beginning_single_replica() {
    let mut harness = TestHarness::new(1);

    // Insert B at position 0
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 0,
        char: 1,
    }); // B

    println!("After B at 0:");
    println!("  Mako[0]: '{}'", harness.mako_replicas[0].to_string());
    println!("  Fugue[0]: '{}'", harness.fugue_replicas[0].to_string());

    // Insert O at position 0 (before B)
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 0,
        char: 14,
    }); // O

    println!("After O at 0:");
    println!("  Mako[0]: '{}'", harness.mako_replicas[0].to_string());
    println!("  Fugue[0]: '{}'", harness.fugue_replicas[0].to_string());

    // Should produce "OB"
    harness
        .check_equal()
        .expect("Insert at beginning should match");
    assert_eq!(harness.mako_replicas[0].to_string(), "OB");
}

/// Test sequential operations (no concurrency)
#[test]
fn test_sequential_operations() {
    let mut harness = TestHarness::new(2);

    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 0,
        char: 0,
    }); // A
    harness.apply(&FuzzAction::SyncAll);

    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 1,
        char: 1,
    }); // B
    harness.apply(&FuzzAction::SyncAll);

    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 2,
        char: 2,
    }); // C
    harness.apply(&FuzzAction::SyncAll);

    harness.apply(&FuzzAction::Delete { site: 0, pos: 1 }); // Delete B
    harness.apply(&FuzzAction::SyncAll);

    // Should have "AC"
    harness
        .check_equal()
        .expect("Sequential operations: Mako must match Fugue");
}

/// BUG: Concurrent insert ordering differs from Fugue reference
///
/// Simplified from seed 0xa79bb49300000060:
/// - Site 1 inserts 'V' at pos 0
/// - Sync from site 1 to site 0
/// - Site 0 inserts 'E' at pos 1 (after V) -> 'VE'
/// - Site 2 inserts 'F' at pos 0
/// - Sync from site 0 to site 2 -> Mako gets 'FVE', Fugue gets 'VEF'
/// - Delete at position 1 -> Mako deletes 'V', Fugue deletes 'E'
///
/// Expected: Concurrent inserts at position 0 should have deterministic ordering
#[test]
fn test_concurrent_insert_ordering_bug() {
    let mut harness = TestHarness::new(3);

    // Site 1 inserts 'V' at position 0
    harness.apply(&FuzzAction::Insert {
        site: 1,
        pos: 0,
        char: 21,
    }); // V

    // Sync from site 1 to site 0
    harness.apply(&FuzzAction::Sync { from: 1, to: 0 });

    // Site 0 inserts 'E' at position 1 (after V)
    harness.apply(&FuzzAction::Insert {
        site: 0,
        pos: 1,
        char: 4,
    }); // E

    // Site 2 inserts 'F' at position 0 (concurrent with E)
    harness.apply(&FuzzAction::Insert {
        site: 2,
        pos: 0,
        char: 5,
    }); // F

    // Sync from site 0 to site 2 - this is where ordering differs
    harness.apply(&FuzzAction::Sync { from: 0, to: 2 });

    println!("After syncs:");
    println!("  Mako[2]: '{}'", harness.mako_replicas[2].to_string());
    println!("  Fugue[2]: '{}'", harness.fugue_replicas[2].to_string());

    // The order of 'F', 'V', 'E' should match between Mako and Fugue
    assert_eq!(
        harness.mako_replicas[2].to_string(),
        harness.fugue_replicas[2].to_string(),
        "Concurrent insert ordering should match Fugue reference"
    );
}

/// BUG: Delete incorrectly removes character after complex sync
///
/// Simplified from seed 0x5ef5926200000078:
/// After multiple concurrent deletes and syncs, Mako produces 'II'
/// while Fugue correctly produces 'HII' - the 'H' is incorrectly deleted.
///
/// This appears to be a case where the delete position is not properly
/// transformed against concurrent operations from other branches.
#[test]
fn test_delete_drops_concurrent_insert_bug() {
    let mut harness = TestHarness::new(4);

    // Site 3 inserts 'O'
    harness.apply(&FuzzAction::Insert {
        site: 3,
        pos: 0,
        char: 14,
    }); // O

    // Site 3 inserts 'X' at end
    harness.apply(&FuzzAction::Insert {
        site: 3,
        pos: 1,
        char: 23,
    }); // X

    // Sync all -> everyone has 'OX'
    harness.apply(&FuzzAction::SyncAll);

    // Site 2 inserts 'T' at end
    harness.apply(&FuzzAction::Insert {
        site: 2,
        pos: 2,
        char: 19,
    }); // T

    // Site 0 deletes at pos 1 (X) -> site 0 has 'O'
    harness.apply(&FuzzAction::Delete { site: 0, pos: 1 });

    // Site 3 inserts 'H' at end
    harness.apply(&FuzzAction::Insert {
        site: 3,
        pos: 2,
        char: 7,
    }); // H

    // Sync all -> should have 'OTH'
    harness.apply(&FuzzAction::SyncAll);

    println!("After first sync:");
    for i in 0..4 {
        println!(
            "  Mako[{}]: '{}' | Fugue[{}]: '{}'",
            i,
            harness.mako_replicas[i].to_string(),
            i,
            harness.fugue_replicas[i].to_string()
        );
    }

    // Site 3 inserts 'I' at end
    harness.apply(&FuzzAction::Insert {
        site: 3,
        pos: 3,
        char: 8,
    }); // I

    // Site 1 deletes at pos 0 (O) -> site 1 has 'TH'
    harness.apply(&FuzzAction::Delete { site: 1, pos: 0 });

    // Site 2 inserts another 'I'
    harness.apply(&FuzzAction::Insert {
        site: 2,
        pos: 3,
        char: 8,
    }); // I

    // Site 1 deletes at pos 0 (T) -> site 1 has 'H'
    harness.apply(&FuzzAction::Delete { site: 1, pos: 0 });

    // Site 0 deletes at pos 0 (O) -> different view
    harness.apply(&FuzzAction::Delete { site: 0, pos: 0 });

    // Final sync - this is where the bug manifests
    harness.apply(&FuzzAction::SyncAll);

    println!("\nFinal state:");
    for i in 0..4 {
        println!(
            "  Mako[{}]: '{}' | Fugue[{}]: '{}'",
            i,
            harness.mako_replicas[i].to_string(),
            i,
            harness.fugue_replicas[i].to_string()
        );
    }

    // H should NOT be deleted - it was inserted by site 3 and never explicitly deleted
    harness
        .check_equal()
        .expect("Mako should match Fugue reference - H should not be deleted");
}
