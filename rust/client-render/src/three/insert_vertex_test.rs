//! [`RsModel::insert_vertex`] gives the vertex the client's search from the first vertex gives, whatever was added,
//! added again without a search, taken off or cleared before.

use fastrsc_java::random::{Lcg, Random};

use crate::three::rs_model::RsModel;

#[test]
fn finds_the_first_equal_vertex_as_the_clients_search_does() {
    let mut random = Lcg::new(5);
    for t in 0..40 {
        let cap = 50 + random.next_int_bound(3000);
        let mut m = RsModel::new(cap, 1);
        let mut reference: Vec<[i32; 3]> = Vec::new();
        let spread = 1 + random.next_int_bound(40);
        for step in 0..6000 {
            let x = random.next_int_bound(spread) * 128;
            let y = -random.next_int_bound(spread);
            let z = random.next_int_bound(spread) * 128;
            let op = random.next_int_bound(1000);
            if op < 900 {
                assert_eq!(search(&mut reference, cap, x, y, z), m.insert_vertex(x, y, z), "model {t}, step {step}");
            } else if op < 980 {
                let got = m.insert_vertex2(x, y, z);
                let expected = if (reference.len() as i32) < cap { reference.len() as i32 } else { -1 };
                if expected >= 0 {
                    reference.push([x, y, z]);
                }
                assert_eq!(expected, got, "added without a search");
            } else if op < 995 {
                let n = random.next_int_bound(5);
                m.remove_faces_and_or_verts(n, 0);
                let keep = reference.len().saturating_sub(n as usize);
                reference.truncate(keep);
            } else {
                m.reset_face_vert_head();
                reference.clear();
            }
            assert_eq!(reference.len() as i32, m.vert_head);
        }
    }
}

/// The client's search: the first equal vertex, else a new one while there is room, else -1.
fn search(reference: &mut Vec<[i32; 3]>, cap: i32, x: i32, y: i32, z: i32) -> i32 {
    if let Some(i) = reference.iter().position(|v| *v == [x, y, z]) {
        return i as i32;
    }
    if reference.len() as i32 >= cap {
        return -1;
    }
    reference.push([x, y, z]);
    reference.len() as i32 - 1
}
