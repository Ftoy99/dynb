//! The isles and everything fixed on them (houses, trees): pictures from art/, placed by `sprites::PROPS`.

use super::{gfx::*, layout::*, sprites::PROPS, Env, Layer};

pub struct Isles {
    plates: [&'static Spr; N],
    props: Vec<(usize, f32, &'static Spr)>,
}
impl Default for Isles {
    fn default() -> Self {
        Isles {
            plates: std::array::from_fn(|i| get(&format!("isle{i}"))),
            props: PROPS.iter().map(|&(i, foot, name)| (i, foot, get(name))).collect(),
        }
    }
}
impl Layer for Isles {
    fn push(&self, env: &Env, out: &mut Out) {
        for (i, s) in self.plates.iter().enumerate() {
            out.sprite(s, at(ISLES[i].x, ISLES[i].y + bob(i, env.t), z::plate(i)));
        }
        for &(i, foot, s) in &self.props {
            // these pictures have the isle centre as origin
            let y = ISLES[i].y + bob(i, env.t);
            out.sprite(s, at(ISLES[i].x, y, z::STAND + y + foot));
        }
    }
}
