//! A Logging filter's restrictions as filters Cloud Monitoring takes, no entry in two of them, so that
//! their counts add up: it joins with OR only restrictions of one kind, cannot negate the resource type
//! and refuses a label the type lacks.

use crate::logs::cloud::query::quoted;

/// One restriction: its field is one of `values`, each as Monitoring writes it.
#[derive(Clone)]
pub(super) struct Restriction {
    pub field: String,
    pub values: Vec<String>,
    pub negated: bool,
}

/// A filter's restrictions, as it joins them.
#[derive(Clone)]
pub(super) enum Node {
    Is(Restriction),
    All(Vec<Node>),
    Any(Vec<Node>),
}

/// The labels of the resources a service runs in: Monitoring refuses one that a type does not have.
const LABELS: [(&str, &[&str]); 3] = [
    (
        "k8s_container",
        &[
            "project_id",
            "location",
            "cluster_name",
            "namespace_name",
            "pod_name",
            "container_name",
        ],
    ),
    (
        "cloud_run_revision",
        &[
            "project_id",
            "location",
            "service_name",
            "revision_name",
            "configuration_name",
        ],
    ),
    (
        "gae_app",
        &["project_id", "module_id", "version_id", "zone"],
    ),
];

/// The most requests one filter may take.
const MOST: usize = 8;

impl Restriction {
    fn is_type(&self) -> bool {
        self.field == "resource.type"
    }

    /// The resource types it takes, when it names them.
    fn types(&self) -> Option<&[String]> {
        let named = self.values.iter().all(|v| v.starts_with('"'));
        (self.is_type() && !self.negated && named).then_some(&self.values)
    }

    /// The resource's label it is about.
    fn label(&self) -> Option<&str> {
        self.field.strip_prefix("resource.labels.")
    }

    /// What OR joins: labels of the metric, or of the resource.
    fn scope(&self) -> &str {
        self.field.rsplit_once('.').map_or("", |(scope, _)| scope)
    }

    fn not(&self) -> Restriction {
        Restriction {
            negated: !self.negated,
            ..self.clone()
        }
    }

    fn write(&self) -> String {
        let not = if self.negated { "NOT " } else { "" };
        let values = match self.values.as_slice() {
            [one] => one.clone(),
            all => format!("one_of({})", all.join(", ")),
        };
        format!("{not}{} = {values}", self.field)
    }
}

/// Restrictions that all hold, each a few of one scope of which one does.
type Every = Vec<Vec<Restriction>>;

pub(super) fn negated(node: Node) -> Node {
    match node {
        Node::Is(is) => Node::Is(is.not()),
        Node::All(all) => Node::Any(all.into_iter().map(negated).collect()),
        Node::Any(any) => Node::All(any.into_iter().map(negated).collect()),
    }
}

/// The resource types `every` takes, when it says.
fn types(every: &Every) -> Option<&[String]> {
    let mut each = every.iter().filter(|any| any.len() == 1);
    each.find_map(|any| any[0].types())
}

/// `every` without what `other` holds too: nothing when that is all of it.
fn without(every: Every, other: &Every) -> Result<Vec<Every>, String> {
    if let (Some(own), Some(others)) = (types(&every), types(other))
        && !own.iter().any(|t| others.contains(t))
    {
        return Ok(vec![every]);
    }
    let mut out = Vec::new();
    // Split at each of its parts: the ones before it hold and it does not.
    let mut before = every;
    for any in other {
        let one = &any[0];
        if one.is_type() {
            let within = types(&before)
                .zip(one.types())
                .is_some_and(|(own, others)| own.iter().all(|t| others.contains(t)));
            if !within {
                return Err("a resource type beside other terms".into());
            }
            continue;
        }
        let mut split = before.clone();
        split.extend(any.iter().map(|is| vec![is.not()]));
        out.push(split);
        before.push(any.clone());
    }
    Ok(out)
}

/// `node` as groups of restrictions, no entry in two of them.
fn apart(node: Node) -> Result<Vec<Every>, String> {
    let done: Vec<Every> = match node {
        Node::Is(is) if is.is_type() && is.negated => return Err("NOT resource.type".into()),
        Node::Is(is) => vec![vec![vec![is]]],
        Node::All(all) => {
            let mut done: Vec<Every> = vec![Vec::new()];
            for node in all {
                let next = apart(node)?;
                done = done
                    .iter()
                    .flat_map(|a| next.iter().map(|b| [a.clone(), b.clone()].concat()))
                    .collect();
            }
            done
        }
        Node::Any(mut any) => {
            let one = any.iter().map(|node| match node {
                Node::Is(is) if !is.is_type() => Some(is.clone()),
                _ => None,
            });
            if let Some(one) = one.collect::<Option<Vec<_>>>()
                && one.iter().all(|is| is.scope() == one[0].scope())
            {
                return Ok(vec![vec![one]]);
            }
            // One restriction first: the easiest to leave out of the rest.
            any.sort_by_key(|node| !matches!(node, Node::Is(_)));
            let mut done: Vec<Every> = Vec::new();
            for node in any {
                let mut fresh = apart(node)?;
                for other in &done {
                    let mut left = Vec::new();
                    for every in fresh {
                        left.extend(without(every, other)?);
                    }
                    fresh = left;
                }
                done.extend(fresh);
            }
            done
        }
    };
    match done.len() {
        0..=MOST => Ok(done),
        _ => Err("the filter".into()),
    }
}

/// Whether a type of `LABELS` has `label`.
fn known(label: &str) -> bool {
    LABELS.iter().any(|(_, labels)| labels.contains(&label))
}

/// `every` without the labels its resource type lacks, which no entry of it has; none when one is
/// asked for. The type is the one it names, else those that have every label it asks for.
fn of_its_type(mut every: Every) -> Option<Every> {
    let named = types(&every);
    let of: Vec<&[&str]> = match named {
        Some([one]) => {
            let own = LABELS.iter().filter(|(name, _)| *one == quoted(name));
            own.map(|(_, labels)| *labels).collect()
        }
        Some(_) => return Some(every),
        None => {
            let one = every.iter().filter(|any| any.len() == 1 && !any[0].negated);
            let asked: Vec<&str> = one.filter_map(|any| any[0].label()).collect();
            if asked.is_empty() || !asked.iter().all(|l| known(l)) {
                return Some(every);
            }
            let of = LABELS.iter().map(|(_, labels)| *labels);
            let of: Vec<&[&str]> = of.filter(|t| asked.iter().all(|l| t.contains(l))).collect();
            if of.is_empty() {
                return None;
            }
            of
        }
    };
    if of.is_empty() {
        return Some(every);
    }
    let named = named.is_some();
    let lacks = |is: &Restriction| {
        is.label()
            .is_some_and(|l| (named || known(l)) && !of.iter().any(|labels| labels.contains(&l)))
    };
    every.retain(|any| !any.iter().any(|is| is.negated && lacks(is)));
    for any in &mut every {
        any.retain(|is| !lacks(is));
    }
    every.iter().all(|any| !any.is_empty()).then_some(every)
}

fn write(every: &Every) -> String {
    let any = |any: &Vec<Restriction>| {
        let each: Vec<String> = any.iter().map(Restriction::write).collect();
        match each.len() {
            1 => each.concat(),
            _ => format!("({})", each.join(" OR ")),
        }
    };
    every.iter().map(any).collect::<Vec<_>>().join(" AND ")
}

/// The filters `node` is in Monitoring's terms, or its first term that has none.
pub(super) fn filters(node: Node) -> Result<Vec<String>, String> {
    let own = apart(node)?.into_iter().filter_map(of_its_type);
    Ok(own.map(|every| write(&every)).collect())
}
