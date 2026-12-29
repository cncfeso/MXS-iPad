//! Rebuild a missing *display* string from the event which supplies a menu.
//! No opcode is executed here. In particular we never re-run a draw, a random
//! number, a string write, a fee or a flag, or read a label from a previous day.
use super::*;

/// Accept a run of style codes and exactly one string slot. Plain slot-only
/// options, inline images, alignment tags and literal captions are out of scope.
fn styled_slot(raw: &str) -> Option<(&str, VarRef)> {
    let mut tail = raw;
    while let Some(rest) = tail
        .strip_prefix(r"\f[")
        .or_else(|| tail.strip_prefix(r"\c["))
    {
        let (arg, after) = rest.split_once(']')?;
        arg.parse::<u16>().ok()?;
        tail = after;
    }
    let prefix = raw.get(..raw.len().checked_sub(tail.len())?)?;
    if prefix.is_empty() {
        return None;
    }
    let var = if let Some(rest) = tail.strip_prefix(r"\s[") {
        VarRef::String(rest.strip_suffix(']')?.parse().ok()?)
    } else {
        VarRef::CommonSelf(
            tail.strip_prefix(r"\cself[")?
                .strip_suffix(']')?
                .parse()
                .ok()?,
        )
    };
    (matches!(var, VarRef::String(_)) || var.is_string_slot()).then_some((prefix, var))
}

/// Only inspect the current menu's setup. Earlier menus may reuse a slot.
/// A non-literal operation (copy, concatenation etc.) is not a usable default.
fn assignments(list: &[EventCommand], slot: VarRef) -> Option<Vec<(usize, &str)>> {
    let mut writes = Vec::new();
    for (pc, cmd) in list.iter().enumerate().rev() {
        if cmd.command_type == OPCODE_CHOICES {
            break;
        }
        if cmd.command_type != OPCODE_STRING
            || cmd.int_args.first().copied().map(VarRef::decode) != Some(slot)
        {
            continue;
        }
        if cmd.int_args.get(1) != Some(&0) {
            return None;
        }
        if let Some(s) = cmd
            .str_args
            .first()
            .map(|s| s.as_str())
            .filter(|s| !s.trim().is_empty())
        {
            writes.push((pc, s));
        }
    }
    Some(writes)
}

/// A plan or job can have many names. Walk up the enclosing numeric
/// conditions, using the interpreter's own comparison and case selection.
/// Require a single common decision tree. No "last non-empty string" rule.
fn selected(
    list: &CommandList,
    mut pc: usize,
    outer: u8,
    scope: &Scope<'_>,
) -> Option<(usize, bool)> {
    let mut active = true;
    loop {
        let depth = list.get(pc)?.branch_depth;
        let marker = list
            .get(..pc)?
            .iter()
            .rposition(|c| c.branch_depth < depth)?;
        let branch = list.get(marker)?;
        if !matches!(branch.command_type, OPCODE_CASE | OPCODE_ELSE) {
            return None;
        }
        pc = list.get(..marker)?.iter().rposition(|c| {
            c.branch_depth <= branch.branch_depth
                && !matches!(c.command_type, OPCODE_CASE | OPCODE_ELSE)
        })?;
        let condition = list.get(pc)?;
        if condition.command_type != OPCODE_CONDITION
            || condition.branch_depth != branch.branch_depth
        {
            return None;
        }
        let target = evaluate_condition(condition, scope)?;
        active &= jump_to_case(list, pc, Some(target)) == marker.checked_add(1)?;
        if branch.branch_depth == outer {
            return Some((pc, active));
        }
        if branch.branch_depth < outer {
            return None;
        }
    }
}

fn resolve<'a>(
    list: &CommandList,
    writes: &[(usize, &'a str)],
    scope: &Scope<'_>,
) -> Option<&'a str> {
    let (_, first) = *writes.first()?;
    if writes.iter().all(|&(_, value)| value == first) {
        return Some(first);
    }
    let outer = writes
        .iter()
        .filter_map(|&(i, _)| list.get(i).map(|c| c.branch_depth))
        .min()?
        .checked_sub(1)?;
    let mut root = None;
    let mut answer = None;
    for &(pc, text) in writes {
        let (owner, active) = selected(list, pc, outer, scope)?;
        if *root.get_or_insert(owner) != owner {
            return None;
        }
        if active && *answer.get_or_insert(text) != text {
            return None;
        }
    }
    answer
}

/// An event can begin with a duplicate of another event's menu. Share a
/// literal only for a global slot, identical header and full ordered template
/// list, and unanimous evidence. Never borrow another event's local variables.
fn duplicate<'a>(events: &'a CommonEvents, menu: &EventCommand, slot: VarRef) -> Option<&'a str> {
    if !matches!(slot, VarRef::String(_)) || menu.str_args.len() < 2 {
        return None;
    }
    let mut known = None;
    for event in events.definitions() {
        for (at, cmd) in event.commands.iter().enumerate() {
            if cmd.command_type == OPCODE_CHOICES
                && cmd.int_args == menu.int_args
                && cmd.str_args == menu.str_args
            {
                for (_, s) in assignments(event.commands.get(..at)?, slot)? {
                    if *known.get_or_insert(s) != s {
                        return None;
                    }
                }
            }
        }
    }
    known
}

/// In a fixed-width menu a full-width gap already supplies the price gutter.
/// Discard only redundant ASCII padding after it, leaving all style codes and
/// the price from the source template intact.
fn compose(prefix: &str, body: &str) -> String {
    if let Some((left, right)) = body.split_once(r"\f[") {
        let tight = left.trim_end_matches(' ');
        if tight.ends_with('　') {
            return format!(r"{prefix}{tight}\f[{right}");
        }
    }
    format!("{prefix}{body}")
}

pub(super) fn choice(
    list: &CommandList,
    at: usize,
    raw: &str,
    expanded: &str,
    scope: &Scope<'_>,
    events: &CommonEvents,
) -> Option<String> {
    let (prefix, slot) = styled_slot(raw)?;
    if expanded != prefix {
        return None;
    }
    let writes = assignments(list.get(..at)?, slot)?;
    let body = if writes.is_empty()
        && list
            .get(..at)?
            .iter()
            .all(|c| c.command_type == OPCODE_COMMENT)
    {
        duplicate(events, list.get(at)?, slot)?
    } else {
        resolve(list, &writes, scope)?
    };
    Some(compose(prefix, body))
}

/// Picture buttons consist of a sprite, a co-located text picture and a
/// hit test of that sprite (124, picture property 8). Never put text on an
/// ordinary decoration, status readout, hidden button or erased picture.
pub(super) fn button(list: &CommandList, at: usize, scope: &Scope<'_>) -> Option<String> {
    let label = list.get(at)?;
    let (prefix, slot) = styled_slot(label.str_args.first()?.as_str())?;
    let sprite = list.get(at.checked_sub(1)?)?;
    let a = &sprite.int_args;
    let b = &label.int_args;
    let id = *a.get(1)?;
    if sprite.command_type != OPCODE_PICTURE
        || sprite.branch_depth != label.branch_depth
        || *a.first()? & 0xff != 0
        || *b.first()? & 0xff != 0x20
        || id.checked_add(1)? != *b.get(1)?
        || a.get(7..9)? != b.get(7..9)?
        || !list.get(at..)?.iter().any(|c| {
            c.command_type == OPCODE_VARIABLE_PLUS && c.int_args.get(1..4) == Some(&[0x4000, id, 8])
        })
    {
        return None;
    }
    let writes = assignments(list.get(..at)?, slot)?;
    let (pc, _) = *writes.first()?;
    let address = *list.get(pc)?.int_args.first()?;
    if !scope.get_string(address)?.is_empty() {
        return None;
    }
    Some(compose(prefix, resolve(list, &writes, scope)?))
}
