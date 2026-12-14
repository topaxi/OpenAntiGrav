use super::*;

/// A pool slot holds its own nodes, not a whole table, and every slot's binding still fits.
#[test]
fn a_pool_costs_its_models_nodes_and_every_binding_fits() {
    let align = 256;
    for nodes in [0, 3, 74, 537, mesh::NODE_ANIM_LIMIT - 1] {
        let pool = NodePool::new(nodes, 1000, align);
        let head = (nodes as u64 + 1) * 64;
        assert!(pool.stride >= head && pool.stride < head + align);
        assert_eq!(pool.stride % align, 0);
        assert_eq!(
            pool.len(),
            999 * pool.stride + mesh_render::NODE_ANIMS_SIZE,
            "the last slot's binding ends at the buffer's end"
        );
    }
    // A three-node effect's thousand slots are under a mebibyte, not tens of them.
    assert!(NodePool::new(3, 1000, align).len() < 1 << 20);
}
