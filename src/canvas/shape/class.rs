use super::scalar;
use std::fmt;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UmlClass {
    pub members: Vec<ClassMember>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum ClassMember {
    Field(ClassField),
    Method(ClassMethod),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClassField {
    pub name: String,
    pub ty: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClassMethod {
    pub signature: String,
    pub return_type: String,
}
impl ClassMember {
    pub fn from_d2(name: String, ty: String) -> Self {
        if name.contains('(') {
            Self::Method(ClassMethod {
                signature: name,
                return_type: ty,
            })
        } else {
            Self::Field(ClassField { name, ty })
        }
    }
    pub fn parts(&self) -> (&str, &str) {
        match self {
            Self::Field(v) => (&v.name, &v.ty),
            Self::Method(v) => (&v.signature, &v.return_type),
        }
    }
    pub fn summary(&self) -> String {
        let (name, ty) = self.parts();
        format!("{name}: {ty}")
    }
}
impl fmt::Display for ClassMember {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, ty) = self.parts();
        write!(f, "{}: {}", scalar(name), scalar(ty))
    }
}
