//! Finds modules, and runs source text.

use super::builtins::new_names;
use super::machine::Machine;
use super::run::Exit;
use crate::modules;
use crate::modules::files;
use crate::reading::code::Code;
use crate::reading::compile::{self, Mode};
use crate::reading::parse;
use crate::reading::tokens::Problem;
use crate::values::dict::SharedDict;
use crate::values::text::Text;
use crate::values::value::{Function, Module, Outcome, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

impl Machine {
    /// Turns something that makes no sense into an exception.
    pub fn syntax_error(&self, problem: &Problem, file: &str) -> Value {
        let class = if problem.is_indentation {
            "IndentationError"
        } else {
            "SyntaxError"
        };
        let error = self.error(class, problem.message.as_str());
        if let Value::Instance(instance) = &error {
            instance.set_field(&self.text("msg"), problem.message.as_str().into());
            instance.set_field(&self.text("filename"), file.into());
            instance.set_field(&self.text("lineno"), Value::Int(problem.line.into()));
        }
        error
    }

    /// Runs statements. `names` is where new names go, if that is not `globals`.
    pub fn execute(
        &self,
        source: &str,
        file: &str,
        globals: &SharedDict,
        names: Option<SharedDict>,
        mode: Mode,
    ) -> Outcome {
        self.sources.borrow_mut().insert(file.into(), source.into());
        let fail = |problem: Problem| self.syntax_error(&problem, file);
        let (block, scopes) = parse::parse(source).map_err(fail)?;
        let code = compile::compile(self, &block, scopes, file, mode).map_err(fail)?;
        drop(block);
        self.run_code(code, globals, names)
    }

    /// Reads a program or an expression, without running it.
    pub fn compile(&self, source: &str, file: &str, is_expression: bool) -> Outcome<Rc<Code>> {
        self.sources.borrow_mut().insert(file.into(), source.into());
        let fail = |problem: Problem| self.syntax_error(&problem, file);
        if is_expression {
            let (expression, scopes) = parse::parse_expression(source.trim()).map_err(fail)?;
            compile::compile_expression(self, &expression, scopes, file, Mode::Names).map_err(fail)
        } else {
            let (block, scopes) = parse::parse(source).map_err(fail)?;
            compile::compile(self, &block, scopes, file, Mode::Names).map_err(fail)
        }
    }

    pub fn run_code(
        &self,
        code: Rc<Code>,
        globals: &SharedDict,
        names: Option<SharedDict>,
    ) -> Outcome {
        let function = Function {
            code,
            globals: globals.clone(),
            defaults: RefCell::new(Rc::new(Vec::new())),
            named_defaults: crate::values::dict::Dict::new().shared(),
            cells: Vec::new(),
            fields: crate::values::dict::Dict::new().shared(),
        };
        let mut slots = Vec::new();
        slots.resize_with(function.code.slots(), || Value::Missing);
        let mut frame = self.frame(&function, slots, names);
        self.deeper(|| match self.run(&mut frame, None)? {
            Exit::Return(value) | Exit::Yield(value) => Ok(value),
        })
    }

    /// Works out one expression.
    pub fn evaluate(
        &self,
        source: &str,
        globals: &SharedDict,
        names: Option<SharedDict>,
    ) -> Outcome {
        let file = "<string>";
        self.sources.borrow_mut().insert(file.into(), source.into());
        let fail = |problem: Problem| self.syntax_error(&problem, file);
        let (expression, scopes) = parse::parse_expression(source).map_err(fail)?;
        let mode = if names.is_some() {
            Mode::Names
        } else {
            Mode::Module
        };
        let code = compile::compile_expression(self, &expression, scopes, file, mode);
        self.run_code(code.map_err(fail)?, globals, names)
    }

    /// Imports a module, with all packages around it. The name can begin with dots.
    pub fn import(&self, name: &Rc<Text>, globals: &SharedDict, is_last: bool) -> Outcome {
        let name = name.as_str();
        let path = name.trim_start_matches('.');
        let up = name.len() - path.len();
        let mut full_name = String::from(path);
        if up > 0 {
            let own = globals.borrow().text(&self.names.name).cloned();
            let own = own.and_then(|own| own.as_text());
            let own = own.as_ref().map_or("", |own| own.as_str());
            let is_package = globals.borrow().text(&self.names.path).is_some();
            let mut parts: Vec<&str> = own.split('.').collect();
            let drops = up - usize::from(is_package);
            if drops >= parts.len() + usize::from(is_package) || own == "__main__" {
                let message = "attempted relative import with no known parent package";
                return Err(self.error("ImportError", message));
            }
            parts.truncate(parts.len() - drops);
            if !path.is_empty() {
                parts.push(path);
            }
            full_name = parts.join(".");
        }
        let mut first = None;
        let mut last = Value::None;
        let mut end = 0;
        for part in full_name.split('.') {
            let start = end;
            end += part.len() + usize::from(end > 0);
            let module = self.load(&full_name[..end])?;
            if start > 0 && self.find_attribute(&last, &self.text(part))?.is_none() {
                self.set_attribute(&last, &self.text(part), module.clone())?;
            }
            first.get_or_insert(module.clone());
            last = module;
        }
        Ok(if is_last { last } else { first.unwrap_or(last) })
    }

    /// Finds one module, or runs it if nobody has imported it yet.
    fn load(&self, name: &str) -> Outcome {
        let key = self.text(name);
        if let Some(module) = self.modules.borrow().text(&key) {
            return Ok(module.clone());
        }
        if let Some(module) = modules::native(self, name)? {
            let module = Value::Module(module);
            self.modules.borrow_mut().set_text(&key, module.clone());
            return Ok(module);
        }
        let (source, file, is_package) = self.find_module(name)?;
        let fields = new_names(self, name);
        fields
            .borrow_mut()
            .set_text(&self.names.file, file.as_str().into());
        if is_package {
            let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
            // The packages that come with this have no folder.
            let is_real = !folder.is_empty();
            let path = Value::list(is_real.then(|| folder.into()).into_iter().collect());
            fields.borrow_mut().set_text(&self.names.path, path);
        }
        let module = Value::Module(Rc::new(Module {
            name: key.clone(),
            fields: fields.clone(),
        }));
        // Modules can import each other, so it has to be there before it is ready.
        self.modules.borrow_mut().set_text(&key, module.clone());
        if let Err(error) = self.execute(&source, &file, &fields, None, Mode::Module) {
            self.modules.borrow_mut().remove_text(&key);
            return Err(error);
        }
        // A module can put something else in its place.
        Ok(self.modules.borrow().text(&key).cloned().unwrap_or(module))
    }

    /// The text of a module, its path, and whether it is a folder with more modules.
    pub fn find_module(&self, name: &str) -> Outcome<(String, String, bool)> {
        if let Some(found) = self.find_file(name)? {
            return Ok(found);
        }
        if let Some(source) = modules::source(name) {
            let is_package = modules::has_more(name);
            return Ok((source.into(), format!("<built-in {name}>"), is_package));
        }
        let error = self.error("ModuleNotFoundError", format!("No module named '{name}'"));
        if let Value::Instance(instance) = &error {
            instance.set_field(&self.text("name"), name.into());
        }
        Err(error)
    }

    /// Looks for the file of a module. Returns the text, the path, and whether it is a
    /// folder with more modules.
    fn find_file(&self, name: &str) -> Outcome<Option<(String, String, bool)>> {
        let (folders, last) = match name.rsplit_once('.') {
            Some((package, last)) => {
                let package = self.modules.borrow().text(&self.text(package)).cloned();
                let path = match package {
                    Some(package) => self.find_attribute(&package, &self.names.path)?,
                    None => None,
                };
                (path, last)
            }
            None => {
                let sys = self.modules.borrow().text(&self.text("sys")).cloned();
                let path = match sys {
                    Some(sys) => self.find_attribute(&sys, &self.text("path"))?,
                    None => None,
                };
                (path, name)
            }
        };
        let Some(folders) = folders else {
            return Ok(None);
        };
        for folder in self.collect(&folders)? {
            let folder = self.string(&folder)?;
            let start = if folder.is_empty() || folder.ends_with('/') {
                folder
            } else {
                format!("{folder}/")
            };
            for (end, is_package) in [("/__init__.py", true), (".py", false)] {
                let path = format!("{start}{last}{end}");
                if let Ok(content) = files::read_all(&path) {
                    let source = self.decode(&content, "utf-8", "strict")?;
                    return Ok(Some((source, path, is_package)));
                }
            }
        }
        Ok(None)
    }

    /// Takes a name out of a module, or a module out of a package.
    pub fn import_from(&self, module: &Value, name: &Rc<Text>) -> Outcome {
        if let Some(value) = self.find_attribute(module, name)? {
            return Ok(value);
        }
        let Value::Module(package) = module else {
            return self.attribute(module, name);
        };
        let full_name = match package.fields.borrow().text(&self.names.name) {
            Some(Value::Text(name)) => name.clone(),
            _ => package.name.clone(),
        };
        let path = format!("{}.{}", full_name.as_str(), name.as_str());
        if package.fields.borrow().text(&self.names.path).is_some() {
            match self.load(&path) {
                Ok(module) => return Ok(module),
                Err(error) if self.is_error(&error, "ModuleNotFoundError") => {}
                Err(error) => return Err(error),
            }
        }
        let file = package.fields.borrow().text(&self.names.file).cloned();
        let place = match file {
            Some(Value::Text(file)) => String::from(file.as_str()),
            _ => "unknown location".into(),
        };
        let (name, module) = (name.as_str(), full_name.as_str());
        let message = format!("cannot import name '{name}' from '{module}' ({place})");
        Err(self.error("ImportError", message))
    }

    /// `from module import *`
    pub fn import_all(&self, module: &Value, names: &SharedDict) -> Outcome<()> {
        let Value::Module(source) = module else {
            return Ok(());
        };
        let all = source.fields.borrow().text(&self.names.all).cloned();
        if let Some(all) = all {
            for name in self.collect(&all)? {
                if let Value::Text(name) = &name {
                    let value = self.attribute(module, name)?;
                    names.borrow_mut().set_text(name, value);
                }
            }
            return Ok(());
        }
        let items: Vec<(Value, Value)> = {
            let fields = source.fields.borrow();
            fields
                .iter()
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect()
        };
        for (name, value) in items {
            if let Value::Text(name) = &name
                && !name.as_str().starts_with('_')
            {
                names.borrow_mut().set_text(name, value);
            }
        }
        Ok(())
    }
}
