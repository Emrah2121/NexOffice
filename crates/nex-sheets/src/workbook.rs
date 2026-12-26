//! The open workbook: sheets, styles, calculation and undo.

use std::cell::Cell as Slot;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use nex_core::MediaStore;

use crate::address::Area;
use crate::formula::eval::{self, Context, Source};
use crate::formula::{Expr, Formula, Read, refs};
use crate::sheet::{Cell, Sheet};
use crate::style::Style;
use crate::value::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Name {
    pub name: Arc<str>,
    /// Sheet id when the name only exists there.
    pub sheet: Option<u32>,
    pub formula: Arc<Formula>,
    pub hidden: bool,
    /// Other attributes from the file.
    pub kept: Vec<(String, String)>,
}

/// Everything undo restores. Cloning shares all data.
#[derive(Debug, Clone, Default)]
pub struct State {
    pub sheets: Vec<Arc<Sheet>>,
    pub names: Arc<Vec<Name>>,
    pub active: usize,
}

impl State {
    pub fn sheet_index(&self, name: &str) -> Option<usize> {
        self.sheets
            .iter()
            .position(|s| refs::same_name(&s.name, name))
    }
}

const UNDO_STEPS: usize = 100;

/// The style of a delimited text file, so that saving does not change it.
#[derive(Debug, Clone, Copy)]
pub struct TextFormat {
    pub separator: char,
    pub decimal_comma: bool,
    /// Whether the file starts with a mark for UTF-8, which Excel needs.
    pub mark: bool,
}

impl Default for TextFormat {
    fn default() -> Self {
        Self {
            separator: ',',
            decimal_comma: false,
            mark: true,
        }
    }
}

#[derive(Debug, Default)]
pub struct Workbook {
    pub state: State,
    /// Only ever grows, so that undo steps keep valid indexes.
    pub styles: Vec<Style>,
    pub date1904: bool,
    /// How the text file it was read from was written.
    pub text: TextFormat,
    /// The sheets as loaded, to tell which ones changed.
    pub loaded: Vec<Arc<Sheet>>,
    /// Number of styles that came from the file. Their indexes are the file's own.
    pub file_styles: usize,
    pub(crate) undo: Vec<(String, State)>,
    pub(crate) redo: Vec<(String, State)>,
    pub(crate) next_id: u32,
    graph: Option<Graph>,
    seed: Slot<u64>,
}

/// Which formulas read which cells.
#[derive(Debug, Default)]
struct Graph {
    formulas: Vec<Node>,
    /// Formula indexes by sheet, column and row.
    places: Vec<BTreeMap<u32, Vec<(u32, u32)>>>,
    readers: HashMap<(u32, u32, u32), Vec<u32>>,
    /// Ranges of more than one cell, by sheet, level and block of rows. See [`blocks`].
    areas: HashMap<(u32, u32, u32), Vec<(Area, u32)>>,
    volatile: Vec<u32>,
}

#[derive(Debug)]
struct Node {
    sheet: usize,
    row: u32,
    col: u32,
    formula: Arc<Formula>,
    reads: Vec<(usize, Area)>,
}

impl Graph {
    fn build(state: &State) -> Self {
        let mut graph = Self {
            places: vec![BTreeMap::new(); state.sheets.len()],
            ..Self::default()
        };
        for (index, sheet) in state.sheets.iter().enumerate() {
            for (row, line) in &sheet.rows {
                for (col, cell) in &line.0 {
                    let Some(formula) = cell.formula.as_ref().filter(|f| f.is_calculated()) else {
                        continue;
                    };
                    let id = graph.formulas.len() as u32;
                    let mut reads = Vec::new();
                    collect_reads(state, index, &formula.reads, &mut reads, 0);
                    for (s, area) in &reads {
                        if area.rows() == 1 && area.cols() == 1 {
                            graph
                                .readers
                                .entry((*s as u32, area.r1, area.c1))
                                .or_default()
                                .push(id);
                        } else {
                            let (level, first, last) = blocks(area);
                            for block in first..=last {
                                let key = (*s as u32, level, block);
                                graph.areas.entry(key).or_default().push((*area, id));
                            }
                        }
                    }
                    graph.places[index]
                        .entry(*col)
                        .or_default()
                        .push((*row, id));
                    if formula.volatile || uses_volatile_name(state, index, &formula.reads, 0) {
                        graph.volatile.push(id);
                    }
                    graph.formulas.push(Node {
                        sheet: index,
                        row: *row,
                        col: *col,
                        formula: formula.clone(),
                        reads,
                    });
                }
            }
        }
        graph
    }

    fn in_area(&self, sheet: usize, area: Area, f: &mut dyn FnMut(u32)) {
        for (_, rows) in self.places[sheet].range(area.c1..=area.c2) {
            let from = rows.partition_point(|r| r.0 < area.r1);
            for (_, id) in rows[from..].iter().take_while(|r| r.0 <= area.r2) {
                f(*id);
            }
        }
    }
}

fn find_name<'a>(state: &'a State, name: &str, sheet: usize) -> Option<&'a Name> {
    let own = state.sheets.get(sheet).map(|s| s.id);
    let matches = |n: &&Name| refs::same_name(&n.name, name);
    state
        .names
        .iter()
        .filter(matches)
        .find(|n| n.sheet.is_some() && n.sheet == own)
        .or_else(|| {
            state
                .names
                .iter()
                .filter(matches)
                .find(|n| n.sheet.is_none())
        })
}

fn collect_reads(
    state: &State,
    own: usize,
    reads: &[Read],
    out: &mut Vec<(usize, Area)>,
    depth: u8,
) {
    for read in reads {
        match read {
            Read::Area(None, area) => out.push((own, *area)),
            Read::Area(Some(name), area) => {
                if let Some(index) = state.sheet_index(name) {
                    out.push((index, *area));
                }
            }
            Read::Name(name) if depth < 16 => {
                if let Some(found) = find_name(state, name, own) {
                    collect_reads(state, own, &found.formula.reads, out, depth + 1);
                }
            }
            Read::Name(_) => {}
        }
    }
}

fn uses_volatile_name(state: &State, own: usize, reads: &[Read], depth: u8) -> bool {
    reads.iter().any(|r| match r {
        Read::Name(name) if depth < 16 => find_name(state, name, own).is_some_and(|n| {
            n.formula.volatile || uses_volatile_name(state, own, &n.formula.reads, depth + 1)
        }),
        _ => false,
    })
}

pub(crate) struct View<'a> {
    state: &'a State,
    date1904: bool,
    now: f64,
    seed: &'a Slot<u64>,
}

impl Source for View<'_> {
    fn value(&self, sheet: usize, row: u32, col: u32) -> Value {
        self.state.sheets[sheet]
            .cell(row, col)
            .map_or(Value::Empty, |c| c.value.clone())
    }
    fn each(&self, sheet: usize, area: Area, visit: &mut dyn FnMut(u32, u32, &Value)) {
        self.state.sheets[sheet].each(area, |r, c, cell| visit(r, c, &cell.value));
    }
    fn used(&self, sheet: usize) -> (u32, u32) {
        let s = &self.state.sheets[sheet];
        (s.last_row(), s.width_used)
    }
    fn sheet(&self, name: &str) -> Option<usize> {
        self.state.sheet_index(name)
    }
    fn name(&self, name: &str, sheet: usize) -> Option<Arc<Expr>> {
        find_name(self.state, name, sheet)?
            .formula
            .expr
            .clone()
            .map(Arc::new)
    }
    fn is_filtered_out(&self, sheet: usize, row: u32) -> bool {
        self.state.sheets[sheet].filtered.contains(&row)
    }
    fn is_subtotal(&self, sheet: usize, row: u32, col: u32) -> bool {
        self.state.sheets[sheet]
            .cell(row, col)
            .and_then(|c| c.formula.as_ref())
            .is_some_and(|f| f.text.to_ascii_uppercase().contains("SUBTOTAL("))
    }
    fn date1904(&self) -> bool {
        self.date1904
    }
    fn now(&self) -> f64 {
        self.now
    }
    fn random(&self) -> f64 {
        // SplitMix64: good enough for RAND, which is not meant for secrets.
        let mut z = self.seed.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
        self.seed.set(z);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Cells whose values changed, by sheet index.
#[derive(Debug)]
pub enum Dirty {
    Cells(Vec<(usize, u32, u32)>),
    All,
}

impl Workbook {
    pub fn blank() -> Self {
        let mut book = Self {
            styles: vec![Style::default()],
            ..Self::default()
        };
        let sheet = book.new_sheet("Sheet1");
        book.state.sheets.push(Arc::new(sheet));
        book
    }

    /// Formulas that were saved without a result.
    pub(crate) fn formulas_without_result(&self) -> Vec<(usize, u32, u32)> {
        let mut out = Vec::new();
        for (index, sheet) in self.state.sheets.iter().enumerate() {
            for (row, line) in &sheet.rows {
                for (col, cell) in &line.0 {
                    if cell.value.is_empty()
                        && cell.formula.as_ref().is_some_and(|f| f.is_calculated())
                    {
                        out.push((index, *row, *col));
                    }
                }
            }
        }
        out
    }

    pub(crate) fn new_sheet(&mut self, name: &str) -> Sheet {
        self.next_id += 1;
        Sheet::new(self.next_id, name)
    }

    pub(crate) fn now(&self) -> f64 {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        crate::date::from_unix(seconds + crate::date::local_offset())
    }

    pub fn style(&self, index: u32) -> &Style {
        self.styles.get(index as usize).unwrap_or(&self.styles[0])
    }

    pub fn intern(&mut self, style: Style) -> u32 {
        // Recent styles are the likely matches, and there are rarely more than a few hundred.
        if let Some(at) = self.styles.iter().rposition(|s| *s == style) {
            return at as u32;
        }
        self.styles.push(style);
        self.styles.len() as u32 - 1
    }

    /// Must be called when formulas, names or sheets change.
    pub(crate) fn forget_graph(&mut self) {
        self.graph = None;
    }

    /// Recalculates what depends on the changed cells. Returns whether formulas refer to
    /// themselves in a circle.
    pub fn recalculate(&mut self, dirty: &Dirty) -> bool {
        let graph = self
            .graph
            .take()
            .unwrap_or_else(|| Graph::build(&self.state));
        if self.seed.get() == 0 {
            self.seed.set(self.now().to_bits() | 1);
        }
        let count = graph.formulas.len();
        let mut pending = vec![false; count];
        let mut queue: Vec<u32> = Vec::new();
        let mut mark = |id: u32, queue: &mut Vec<u32>| {
            if !std::mem::replace(&mut pending[id as usize], true) {
                queue.push(id);
            }
        };
        match dirty {
            Dirty::All => (0..count as u32).for_each(|id| mark(id, &mut queue)),
            Dirty::Cells(cells) => {
                for (sheet, row, col) in cells {
                    readers(&graph, *sheet, *row, *col, &mut |id| mark(id, &mut queue));
                    graph.in_area(*sheet, Area::cell(*row, *col), &mut |id| {
                        mark(id, &mut queue);
                    });
                }
                for id in &graph.volatile {
                    mark(*id, &mut queue);
                }
            }
        }
        let mut at = 0;
        while at < queue.len() && queue.len() < count {
            let node = &graph.formulas[queue[at] as usize];
            readers(&graph, node.sheet, node.row, node.col, &mut |id| {
                mark(id, &mut queue);
            });
            at += 1;
        }
        let circular = self.calculate(&graph, &queue, &pending);
        self.graph = Some(graph);
        circular
    }

    /// Calculates the pending formulas, each after everything it reads.
    fn calculate(&mut self, graph: &Graph, queue: &[u32], pending: &[bool]) -> bool {
        #[derive(Clone, Copy, PartialEq)]
        enum Mark {
            New,
            Open,
            Circular,
            Done,
        }
        let mut marks = vec![Mark::New; pending.len()];
        let now = self.now();
        let mut circular = false;
        let mut stack: Vec<u32> = Vec::new();
        let mut before = Vec::new();
        for start in queue {
            stack.push(*start);
            while let Some(&id) = stack.last() {
                let i = id as usize;
                match marks[i] {
                    Mark::Done => {
                        stack.pop();
                    }
                    Mark::New => {
                        marks[i] = Mark::Open;
                        before.clear();
                        for (sheet, area) in &graph.formulas[i].reads {
                            graph.in_area(*sheet, *area, &mut |other| {
                                if pending[other as usize] {
                                    before.push(other);
                                }
                            });
                        }
                        for &other in &before {
                            match marks[other as usize] {
                                Mark::New => stack.push(other),
                                Mark::Done => {}
                                Mark::Open | Mark::Circular => {
                                    // Everything opened since `other` is part of the circle.
                                    circular = true;
                                    marks[other as usize] = Mark::Circular;
                                    for open in stack.iter().rev().take_while(|o| **o != other) {
                                        if marks[*open as usize] == Mark::Open {
                                            marks[*open as usize] = Mark::Circular;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    mark @ (Mark::Open | Mark::Circular) => {
                        stack.pop();
                        let node = &graph.formulas[i];
                        let value = if mark == Mark::Circular {
                            Value::Number(0.0)
                        } else {
                            let view = View {
                                state: &self.state,
                                date1904: self.date1904,
                                now,
                                seed: &self.seed,
                            };
                            let context = Context {
                                source: &view,
                                sheet: node.sheet,
                                row: node.row,
                                col: node.col,
                                array: false,
                                depth: 0,
                            };
                            node.formula
                                .expr
                                .as_ref()
                                .map_or(Value::Empty, |e| eval::evaluate(e, &context))
                        };
                        marks[i] = Mark::Done;
                        self.store(node, value);
                    }
                }
            }
        }
        circular
    }

    fn store(&mut self, node: &Node, value: Value) {
        let sheet = &mut self.state.sheets[node.sheet];
        if sheet
            .cell(node.row, node.col)
            .is_some_and(|c| c.value == value)
        {
            return;
        }
        Arc::make_mut(sheet).change(node.row, node.col, |c| c.value = value);
    }

    /// Calculates an expression without storing it, such as a chart range.
    pub fn values(&self, reference: &str) -> Vec<Vec<Value>> {
        let Ok(Some(Expr::Ref(r))) = crate::formula::parser::parse(reference) else {
            return Vec::new();
        };
        let Some(index) = r
            .sheet
            .as_deref()
            .map_or(Some(self.state.active), |s| self.state.sheet_index(s))
        else {
            return Vec::new();
        };
        let sheet = &self.state.sheets[index];
        let area = Area {
            r2: r.area.r2.min(sheet.last_row().max(r.area.r1 + 1) - 1),
            c2: r.area.c2.min(sheet.width_used.max(r.area.c1 + 1) - 1),
            ..r.area
        };
        if u64::from(area.rows()) * u64::from(area.cols()) > 200_000 {
            return Vec::new();
        }
        let mut out = vec![vec![Value::Empty; area.cols() as usize]; area.rows() as usize];
        sheet.each(area, |r, c, cell| {
            out[(r - area.r1) as usize][(c - area.c1) as usize] = cell.value.clone();
        });
        out
    }

    /// Names of the steps that undo and redo would take.
    pub fn history(&self) -> (Option<String>, Option<String>) {
        let name = |list: &[(String, State)]| list.last().map(|u| u.0.clone());
        (name(&self.undo), name(&self.redo))
    }

    pub fn forget_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub fn undo(&mut self) -> Option<String> {
        let (label, state) = self.undo.pop()?;
        let current = std::mem::replace(&mut self.state, state);
        self.redo.push((label.clone(), current));
        self.graph = None;
        Some(label)
    }

    pub fn redo(&mut self) -> Option<String> {
        let (label, state) = self.redo.pop()?;
        let current = std::mem::replace(&mut self.state, state);
        self.undo.push((label.clone(), current));
        self.graph = None;
        Some(label)
    }

    pub(crate) fn remember(&mut self, label: &str, before: State) {
        self.redo.clear();
        self.undo.push((label.into(), before));
        if self.undo.len() > UNDO_STEPS {
            self.undo.remove(0);
        }
    }

    /// The largest object id in use plus one.
    pub(crate) fn next_object(&self) -> u32 {
        let ids = self
            .state
            .sheets
            .iter()
            .flat_map(|s| s.objects.iter().map(|o| o.id));
        ids.max().map_or(1, |id| id + 1)
    }

    pub fn cell(&self, sheet: usize, row: u32, col: u32) -> Option<&Cell> {
        self.state.sheets.get(sheet)?.cell(row, col)
    }
}

/// Ranges are filed under blocks of 16 rows, or of larger blocks when they are taller, so
/// that finding the formulas that read a cell does not have to look at all of them.
const LEVELS: u32 = 6;

fn shift_of(level: u32) -> u32 {
    4 + 3 * level
}

fn blocks(area: &Area) -> (u32, u32, u32) {
    let fits = |level: &u32| (area.r2 >> shift_of(*level)) - (area.r1 >> shift_of(*level)) < 8;
    let level = (0..LEVELS).find(fits).unwrap_or(LEVELS - 1);
    (
        level,
        area.r1 >> shift_of(level),
        area.r2 >> shift_of(level),
    )
}

fn readers(graph: &Graph, sheet: usize, row: u32, col: u32, f: &mut dyn FnMut(u32)) {
    if let Some(ids) = graph.readers.get(&(sheet as u32, row, col)) {
        ids.iter().for_each(|id| f(*id));
    }
    for level in 0..LEVELS {
        let key = (sheet as u32, level, row >> shift_of(level));
        for (area, id) in graph.areas.get(&key).into_iter().flatten() {
            if area.contains(row, col) {
                f(*id);
            }
        }
    }
}

/// A workbook read from a file, with its pictures.
#[derive(Debug)]
pub struct Loaded {
    pub book: Workbook,
    pub warnings: Vec<String>,
}

pub type Media = MediaStore;
