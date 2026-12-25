target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%class.matrix.float.2.3 = type { [2 x <3 x float>] }
%struct.Part = type { [2 x %class.matrix.float.2.3], %class.matrix.float.2.3, i32 }
%struct.Whole = type { %struct.Part, [2 x %class.matrix.float.2.3], [2 x %class.matrix.float.2.3], <3 x i32> }

; Function Attrs: nounwind
define %class.matrix.float.2.3 @"\01?one@@YA?AV?$matrix@M$01$02@@V1@0AIAV1@1@Z"(%class.matrix.float.2.3 %0, %class.matrix.float.2.3 %1, %class.matrix.float.2.3* noalias nocapture dereferenceable(24) %2, %class.matrix.float.2.3* noalias nocapture dereferenceable(24) %3) #0 {
  %5 = alloca <6 x float>, align 4
  %6 = alloca <6 x float>, align 4
  %7 = alloca [6 x float], align 4
  %8 = alloca [6 x float], align 4
  %9 = alloca <6 x float>, align 4
  %10 = bitcast <6 x float>* %5 to %class.matrix.float.2.3*
  store %class.matrix.float.2.3 %0, %class.matrix.float.2.3* %10, align 4
  %11 = load <6 x float>, <6 x float>* %5, align 4
  %12 = extractelement <6 x float> %11, i32 0
  %13 = extractelement <6 x float> %11, i32 1
  %14 = extractelement <6 x float> %11, i32 2
  %15 = extractelement <6 x float> %11, i32 3
  %16 = extractelement <6 x float> %11, i32 4
  %17 = extractelement <6 x float> %11, i32 5
  %18 = bitcast <6 x float>* %6 to %class.matrix.float.2.3*
  store %class.matrix.float.2.3 %1, %class.matrix.float.2.3* %18, align 4
  %19 = load <6 x float>, <6 x float>* %6, align 4
  %20 = extractelement <6 x float> %19, i32 1
  %21 = bitcast %class.matrix.float.2.3* %2 to <6 x float>*
  %22 = load <6 x float>, <6 x float>* %21, align 4
  %23 = extractelement <6 x float> %22, i32 0
  %24 = extractelement <6 x float> %22, i32 1
  %25 = extractelement <6 x float> %22, i32 2
  %26 = extractelement <6 x float> %22, i32 3
  %27 = extractelement <6 x float> %22, i32 4
  %28 = extractelement <6 x float> %22, i32 5
  %29 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 0
  store float %23, float* %29, align 4
  %30 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 1
  store float %24, float* %30, align 4
  %31 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 2
  store float %25, float* %31, align 4
  %32 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 3
  store float %26, float* %32, align 4
  %33 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 4
  store float %27, float* %33, align 4
  %34 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 5
  store float %28, float* %34, align 4
  %35 = bitcast %class.matrix.float.2.3* %3 to <6 x float>*
  %36 = load <6 x float>, <6 x float>* %35, align 4
  %37 = extractelement <6 x float> %36, i32 0
  %38 = extractelement <6 x float> %36, i32 1
  %39 = extractelement <6 x float> %36, i32 2
  %40 = extractelement <6 x float> %36, i32 3
  %41 = extractelement <6 x float> %36, i32 4
  %42 = extractelement <6 x float> %36, i32 5
  %43 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 0
  store float %37, float* %43, align 4
  %44 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 1
  store float %39, float* %44, align 4
  %45 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 2
  store float %41, float* %45, align 4
  %46 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 3
  store float %38, float* %46, align 4
  %47 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 4
  store float %40, float* %47, align 4
  %48 = getelementptr [6 x float], [6 x float]* %8, i32 0, i32 5
  store float %42, float* %48, align 4
  store float %12, float* %32, align 4
  store float %13, float* %33, align 4
  store float %14, float* %34, align 4
  %49 = load float, float* %48, align 4
  %50 = fadd fast float %49, %20
  store float %50, float* %48, align 4
  %51 = load float, float* %43, align 4
  %52 = load float, float* %44, align 4
  %53 = load float, float* %45, align 4
  %54 = load float, float* %46, align 4
  %55 = load float, float* %47, align 4
  %56 = load float, float* %48, align 4
  %57 = fadd fast float %12, %51
  %58 = fadd fast float %13, %52
  %59 = fadd fast float %14, %53
  %60 = fadd fast float %15, %54
  %61 = fadd fast float %16, %55
  %62 = fadd fast float %17, %56
  %63 = load float, float* %29, align 4
  %64 = load float, float* %30, align 4
  %65 = load float, float* %31, align 4
  %66 = load float, float* %32, align 4
  %67 = load float, float* %33, align 4
  %68 = load float, float* %34, align 4
  %69 = insertelement <6 x float> zeroinitializer, float %63, i32 0
  %70 = insertelement <6 x float> %69, float %64, i32 1
  %71 = insertelement <6 x float> %70, float %65, i32 2
  %72 = insertelement <6 x float> %71, float %66, i32 3
  %73 = insertelement <6 x float> %72, float %67, i32 4
  %74 = insertelement <6 x float> %73, float %68, i32 5
  store <6 x float> %74, <6 x float>* %21, align 4
  %75 = load float, float* %43, align 4
  %76 = load float, float* %44, align 4
  %77 = load float, float* %45, align 4
  %78 = load float, float* %46, align 4
  %79 = load float, float* %47, align 4
  %80 = load float, float* %48, align 4
  %81 = insertelement <6 x float> zeroinitializer, float %75, i32 0
  %82 = insertelement <6 x float> %81, float %78, i32 1
  %83 = insertelement <6 x float> %82, float %76, i32 2
  %84 = insertelement <6 x float> %83, float %79, i32 3
  %85 = insertelement <6 x float> %84, float %77, i32 4
  %86 = insertelement <6 x float> %85, float %80, i32 5
  store <6 x float> %86, <6 x float>* %35, align 4
  %87 = insertelement <6 x float> zeroinitializer, float %57, i32 0
  %88 = insertelement <6 x float> %87, float %58, i32 1
  %89 = insertelement <6 x float> %88, float %59, i32 2
  %90 = insertelement <6 x float> %89, float %60, i32 3
  %91 = insertelement <6 x float> %90, float %61, i32 4
  %92 = insertelement <6 x float> %91, float %62, i32 5
  %93 = bitcast <6 x float>* %9 to %class.matrix.float.2.3*
  store <6 x float> %92, <6 x float>* %9, align 4
  %94 = load %class.matrix.float.2.3, %class.matrix.float.2.3* %93, align 4
  ret %class.matrix.float.2.3 %94
}

; Function Attrs: nounwind
define void @"\01?change@@YA?AUWhole@@U1@U1@UPart@@H@Z"(%struct.Whole* noalias nocapture sret %0, %struct.Whole* nocapture readonly %1, %struct.Whole* noalias nocapture %2, %struct.Part* noalias nocapture %3, i32 %4) #1 {
  %6 = alloca [12 x float], align 4
  %7 = alloca [6 x float], align 4
  %8 = alloca [12 x float], align 4
  %9 = alloca [12 x float], align 4
  %10 = alloca [3 x i32], align 4
  %11 = alloca [12 x float], align 4
  %12 = alloca [6 x float], align 4
  %13 = alloca [12 x float], align 4
  %14 = alloca [12 x float], align 4
  %15 = alloca [6 x float], align 4
  %16 = getelementptr %struct.Whole, %struct.Whole* %1, i32 0, i32 0, i32 0, i32 0
  %17 = bitcast %class.matrix.float.2.3* %16 to <6 x float>*
  %18 = load <6 x float>, <6 x float>* %17, align 4
  %19 = extractelement <6 x float> %18, i32 0
  %20 = extractelement <6 x float> %18, i32 1
  %21 = extractelement <6 x float> %18, i32 2
  %22 = extractelement <6 x float> %18, i32 3
  %23 = extractelement <6 x float> %18, i32 4
  %24 = extractelement <6 x float> %18, i32 5
  %25 = getelementptr %struct.Whole, %struct.Whole* %1, i32 0, i32 0, i32 0, i32 1
  %26 = bitcast %class.matrix.float.2.3* %25 to <6 x float>*
  %27 = load <6 x float>, <6 x float>* %26, align 4
  %28 = extractelement <6 x float> %27, i32 0
  %29 = extractelement <6 x float> %27, i32 1
  %30 = extractelement <6 x float> %27, i32 2
  %31 = extractelement <6 x float> %27, i32 3
  %32 = extractelement <6 x float> %27, i32 4
  %33 = extractelement <6 x float> %27, i32 5
  %34 = getelementptr %struct.Whole, %struct.Whole* %1, i32 0, i32 0, i32 2
  %35 = load i32, i32* %34, align 4
  %36 = getelementptr %struct.Whole, %struct.Whole* %1, i32 0, i32 1, i32 0
  %37 = bitcast %class.matrix.float.2.3* %36 to <6 x float>*
  %38 = load <6 x float>, <6 x float>* %37, align 4
  %39 = extractelement <6 x float> %38, i32 0
  %40 = extractelement <6 x float> %38, i32 1
  %41 = extractelement <6 x float> %38, i32 2
  %42 = extractelement <6 x float> %38, i32 3
  %43 = extractelement <6 x float> %38, i32 4
  %44 = extractelement <6 x float> %38, i32 5
  %45 = getelementptr %struct.Whole, %struct.Whole* %1, i32 0, i32 1, i32 1
  %46 = bitcast %class.matrix.float.2.3* %45 to <6 x float>*
  %47 = load <6 x float>, <6 x float>* %46, align 4
  %48 = extractelement <6 x float> %47, i32 0
  %49 = extractelement <6 x float> %47, i32 1
  %50 = extractelement <6 x float> %47, i32 2
  %51 = extractelement <6 x float> %47, i32 3
  %52 = extractelement <6 x float> %47, i32 4
  %53 = extractelement <6 x float> %47, i32 5
  %54 = getelementptr %struct.Whole, %struct.Whole* %1, i32 0, i32 2, i32 0
  %55 = bitcast %class.matrix.float.2.3* %54 to <6 x float>*
  %56 = load <6 x float>, <6 x float>* %55, align 4
  %57 = extractelement <6 x float> %56, i32 0
  %58 = extractelement <6 x float> %56, i32 1
  %59 = extractelement <6 x float> %56, i32 2
  %60 = extractelement <6 x float> %56, i32 3
  %61 = extractelement <6 x float> %56, i32 4
  %62 = extractelement <6 x float> %56, i32 5
  %63 = getelementptr %struct.Whole, %struct.Whole* %1, i32 0, i32 2, i32 1
  %64 = bitcast %class.matrix.float.2.3* %63 to <6 x float>*
  %65 = load <6 x float>, <6 x float>* %64, align 4
  %66 = extractelement <6 x float> %65, i32 0
  %67 = extractelement <6 x float> %65, i32 1
  %68 = extractelement <6 x float> %65, i32 2
  %69 = extractelement <6 x float> %65, i32 3
  %70 = extractelement <6 x float> %65, i32 4
  %71 = extractelement <6 x float> %65, i32 5
  %72 = getelementptr %struct.Whole, %struct.Whole* %1, i32 0, i32 3
  %73 = load <3 x i32>, <3 x i32>* %72, align 4
  %74 = extractelement <3 x i32> %73, i32 0
  %75 = extractelement <3 x i32> %73, i32 1
  %76 = extractelement <3 x i32> %73, i32 2
  %77 = getelementptr %struct.Whole, %struct.Whole* %2, i32 0, i32 0, i32 0, i32 0
  %78 = bitcast %class.matrix.float.2.3* %77 to <6 x float>*
  %79 = load <6 x float>, <6 x float>* %78, align 4
  %80 = extractelement <6 x float> %79, i32 0
  %81 = extractelement <6 x float> %79, i32 1
  %82 = extractelement <6 x float> %79, i32 2
  %83 = extractelement <6 x float> %79, i32 3
  %84 = extractelement <6 x float> %79, i32 4
  %85 = extractelement <6 x float> %79, i32 5
  %86 = getelementptr %struct.Whole, %struct.Whole* %2, i32 0, i32 0, i32 0, i32 1
  %87 = bitcast %class.matrix.float.2.3* %86 to <6 x float>*
  %88 = load <6 x float>, <6 x float>* %87, align 4
  %89 = extractelement <6 x float> %88, i32 0
  %90 = extractelement <6 x float> %88, i32 1
  %91 = extractelement <6 x float> %88, i32 2
  %92 = extractelement <6 x float> %88, i32 3
  %93 = extractelement <6 x float> %88, i32 4
  %94 = extractelement <6 x float> %88, i32 5
  %95 = getelementptr %struct.Whole, %struct.Whole* %2, i32 0, i32 0, i32 1
  %96 = bitcast %class.matrix.float.2.3* %95 to <6 x float>*
  %97 = load <6 x float>, <6 x float>* %96, align 4
  %98 = extractelement <6 x float> %97, i32 0
  %99 = extractelement <6 x float> %97, i32 1
  %100 = extractelement <6 x float> %97, i32 2
  %101 = extractelement <6 x float> %97, i32 3
  %102 = extractelement <6 x float> %97, i32 4
  %103 = extractelement <6 x float> %97, i32 5
  %104 = getelementptr %struct.Whole, %struct.Whole* %2, i32 0, i32 0, i32 2
  %105 = load i32, i32* %104, align 4
  %106 = getelementptr %struct.Whole, %struct.Whole* %2, i32 0, i32 1, i32 0
  %107 = bitcast %class.matrix.float.2.3* %106 to <6 x float>*
  %108 = load <6 x float>, <6 x float>* %107, align 4
  %109 = extractelement <6 x float> %108, i32 0
  %110 = extractelement <6 x float> %108, i32 1
  %111 = extractelement <6 x float> %108, i32 2
  %112 = extractelement <6 x float> %108, i32 3
  %113 = extractelement <6 x float> %108, i32 4
  %114 = extractelement <6 x float> %108, i32 5
  %115 = getelementptr %struct.Whole, %struct.Whole* %2, i32 0, i32 1, i32 1
  %116 = bitcast %class.matrix.float.2.3* %115 to <6 x float>*
  %117 = load <6 x float>, <6 x float>* %116, align 4
  %118 = extractelement <6 x float> %117, i32 0
  %119 = extractelement <6 x float> %117, i32 1
  %120 = extractelement <6 x float> %117, i32 2
  %121 = extractelement <6 x float> %117, i32 3
  %122 = extractelement <6 x float> %117, i32 4
  %123 = extractelement <6 x float> %117, i32 5
  %124 = getelementptr %struct.Whole, %struct.Whole* %2, i32 0, i32 2, i32 0
  %125 = bitcast %class.matrix.float.2.3* %124 to <6 x float>*
  %126 = load <6 x float>, <6 x float>* %125, align 4
  %127 = extractelement <6 x float> %126, i32 0
  %128 = extractelement <6 x float> %126, i32 1
  %129 = extractelement <6 x float> %126, i32 2
  %130 = extractelement <6 x float> %126, i32 3
  %131 = extractelement <6 x float> %126, i32 4
  %132 = extractelement <6 x float> %126, i32 5
  %133 = getelementptr %struct.Whole, %struct.Whole* %2, i32 0, i32 2, i32 1
  %134 = bitcast %class.matrix.float.2.3* %133 to <6 x float>*
  %135 = load <6 x float>, <6 x float>* %134, align 4
  %136 = extractelement <6 x float> %135, i32 0
  %137 = extractelement <6 x float> %135, i32 1
  %138 = extractelement <6 x float> %135, i32 2
  %139 = extractelement <6 x float> %135, i32 3
  %140 = extractelement <6 x float> %135, i32 4
  %141 = extractelement <6 x float> %135, i32 5
  %142 = getelementptr %struct.Whole, %struct.Whole* %2, i32 0, i32 3
  %143 = load <3 x i32>, <3 x i32>* %142, align 4
  %144 = extractelement <3 x i32> %143, i32 0
  %145 = extractelement <3 x i32> %143, i32 1
  %146 = extractelement <3 x i32> %143, i32 2
  %147 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 0
  store float %80, float* %147, align 4
  %148 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 1
  store float %81, float* %148, align 4
  %149 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 2
  store float %82, float* %149, align 4
  %150 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 3
  store float %83, float* %150, align 4
  %151 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 4
  store float %84, float* %151, align 4
  %152 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 5
  store float %85, float* %152, align 4
  %153 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 6
  store float %89, float* %153, align 4
  %154 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 7
  store float %90, float* %154, align 4
  %155 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 8
  store float %91, float* %155, align 4
  %156 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 9
  store float %92, float* %156, align 4
  %157 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 10
  store float %93, float* %157, align 4
  %158 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 11
  store float %94, float* %158, align 4
  %159 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 0
  store float %98, float* %159, align 4
  %160 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 1
  store float %100, float* %160, align 4
  %161 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 2
  store float %102, float* %161, align 4
  %162 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 3
  store float %99, float* %162, align 4
  %163 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 4
  store float %101, float* %163, align 4
  %164 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 5
  store float %103, float* %164, align 4
  %165 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 0
  store float %109, float* %165, align 4
  %166 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 1
  store float %110, float* %166, align 4
  %167 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 2
  store float %111, float* %167, align 4
  %168 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 3
  store float %112, float* %168, align 4
  %169 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 4
  store float %113, float* %169, align 4
  %170 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 5
  store float %114, float* %170, align 4
  %171 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 6
  store float %118, float* %171, align 4
  %172 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 7
  store float %119, float* %172, align 4
  %173 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 8
  store float %120, float* %173, align 4
  %174 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 9
  store float %121, float* %174, align 4
  %175 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 10
  store float %122, float* %175, align 4
  %176 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 11
  store float %123, float* %176, align 4
  %177 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 0
  store float %127, float* %177, align 4
  %178 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 1
  store float %129, float* %178, align 4
  %179 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 2
  store float %131, float* %179, align 4
  %180 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 3
  store float %128, float* %180, align 4
  %181 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 4
  store float %130, float* %181, align 4
  %182 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 5
  store float %132, float* %182, align 4
  %183 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 6
  store float %136, float* %183, align 4
  %184 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 7
  store float %138, float* %184, align 4
  %185 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 8
  store float %140, float* %185, align 4
  %186 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 9
  store float %137, float* %186, align 4
  %187 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 10
  store float %139, float* %187, align 4
  %188 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 11
  store float %141, float* %188, align 4
  %189 = getelementptr [3 x i32], [3 x i32]* %10, i32 0, i32 0
  store i32 %144, i32* %189, align 4
  %190 = getelementptr [3 x i32], [3 x i32]* %10, i32 0, i32 1
  store i32 %145, i32* %190, align 4
  %191 = getelementptr [3 x i32], [3 x i32]* %10, i32 0, i32 2
  store i32 %146, i32* %191, align 4
  %192 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 0
  store float %19, float* %192, align 4
  %193 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 1
  store float %20, float* %193, align 4
  %194 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 2
  store float %21, float* %194, align 4
  %195 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 3
  store float %22, float* %195, align 4
  %196 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 4
  store float %23, float* %196, align 4
  %197 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 5
  store float %24, float* %197, align 4
  %198 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 6
  store float %28, float* %198, align 4
  %199 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 7
  store float %29, float* %199, align 4
  %200 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 8
  store float %30, float* %200, align 4
  %201 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 9
  store float %31, float* %201, align 4
  %202 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 10
  store float %32, float* %202, align 4
  %203 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 11
  store float %33, float* %203, align 4
  %204 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 0
  store float %39, float* %204, align 4
  %205 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 1
  store float %40, float* %205, align 4
  %206 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 2
  store float %41, float* %206, align 4
  %207 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 3
  store float %42, float* %207, align 4
  %208 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 4
  store float %43, float* %208, align 4
  %209 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 5
  store float %44, float* %209, align 4
  %210 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 6
  store float %48, float* %210, align 4
  %211 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 7
  store float %49, float* %211, align 4
  %212 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 8
  store float %50, float* %212, align 4
  %213 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 9
  store float %51, float* %213, align 4
  %214 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 10
  store float %52, float* %214, align 4
  %215 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 11
  store float %53, float* %215, align 4
  %216 = getelementptr [6 x float], [6 x float]* %15, i32 0, i32 0
  store float %66, float* %216, align 4
  %217 = getelementptr [6 x float], [6 x float]* %15, i32 0, i32 1
  store float %68, float* %217, align 4
  %218 = getelementptr [6 x float], [6 x float]* %15, i32 0, i32 2
  store float %70, float* %218, align 4
  %219 = getelementptr [6 x float], [6 x float]* %15, i32 0, i32 3
  store float %67, float* %219, align 4
  %220 = getelementptr [6 x float], [6 x float]* %15, i32 0, i32 4
  store float %69, float* %220, align 4
  %221 = getelementptr [6 x float], [6 x float]* %15, i32 0, i32 5
  store float %71, float* %221, align 4
  %222 = load float, float* %147, align 4
  %223 = load float, float* %148, align 4
  %224 = load float, float* %149, align 4
  %225 = load float, float* %150, align 4
  %226 = load float, float* %151, align 4
  %227 = load float, float* %152, align 4
  %228 = load float, float* %153, align 4
  %229 = load float, float* %154, align 4
  %230 = load float, float* %155, align 4
  %231 = load float, float* %156, align 4
  %232 = load float, float* %157, align 4
  %233 = load float, float* %158, align 4
  %234 = load float, float* %159, align 4
  %235 = load float, float* %160, align 4
  %236 = load float, float* %161, align 4
  %237 = load float, float* %162, align 4
  %238 = load float, float* %163, align 4
  %239 = load float, float* %164, align 4
  %240 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 0
  store float %222, float* %240, align 4
  %241 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 1
  store float %223, float* %241, align 4
  %242 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 2
  store float %224, float* %242, align 4
  %243 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 3
  store float %225, float* %243, align 4
  %244 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 4
  store float %226, float* %244, align 4
  %245 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 5
  store float %227, float* %245, align 4
  %246 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 6
  store float %228, float* %246, align 4
  %247 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 7
  store float %229, float* %247, align 4
  %248 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 8
  store float %230, float* %248, align 4
  %249 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 9
  store float %231, float* %249, align 4
  %250 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 10
  store float %232, float* %250, align 4
  %251 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 11
  store float %233, float* %251, align 4
  %252 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 0
  store float %234, float* %252, align 4
  %253 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 1
  store float %235, float* %253, align 4
  %254 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 2
  store float %236, float* %254, align 4
  %255 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 3
  store float %237, float* %255, align 4
  %256 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 4
  store float %238, float* %256, align 4
  %257 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 5
  store float %239, float* %257, align 4
  %258 = mul i32 %4, 3
  %259 = getelementptr [6 x float], [6 x float]* %15, i32 0, i32 %258
  %260 = load float, float* %259, align 4
  %261 = add i32 %258, 1
  %262 = getelementptr [6 x float], [6 x float]* %15, i32 0, i32 %261
  %263 = load float, float* %262, align 4
  %264 = add i32 %258, 2
  %265 = getelementptr [6 x float], [6 x float]* %15, i32 0, i32 %264
  %266 = load float, float* %265, align 4
  %267 = mul i32 %4, 6
  %268 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %267
  store float %260, float* %268, align 4
  %269 = add i32 %267, 1
  %270 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %269
  store float %263, float* %270, align 4
  %271 = add i32 %267, 2
  %272 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %271
  store float %266, float* %272, align 4
  %273 = add i32 %267, 5
  %274 = getelementptr [12 x float], [12 x float]* %14, i32 0, i32 %273
  %275 = load float, float* %274, align 4
  %276 = add i32 %267, %4
  %277 = add i32 %276, 3
  %278 = getelementptr [12 x float], [12 x float]* %9, i32 0, i32 %277
  store float %275, float* %278, align 4
  %279 = load float, float* %216, align 4
  %280 = load float, float* %217, align 4
  %281 = load float, float* %218, align 4
  %282 = load float, float* %219, align 4
  %283 = load float, float* %220, align 4
  %284 = load float, float* %221, align 4
  store float %57, float* %147, align 4
  store float %59, float* %148, align 4
  store float %61, float* %149, align 4
  store float %58, float* %150, align 4
  store float %60, float* %151, align 4
  store float %62, float* %152, align 4
  store float %279, float* %153, align 4
  store float %280, float* %154, align 4
  store float %281, float* %155, align 4
  store float %282, float* %156, align 4
  store float %283, float* %157, align 4
  store float %284, float* %158, align 4
  %285 = load float, float* %268, align 4
  %286 = load float, float* %270, align 4
  %287 = load float, float* %272, align 4
  %288 = add i32 %267, 3
  %289 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %288
  %290 = load float, float* %289, align 4
  %291 = add i32 %267, 4
  %292 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %291
  %293 = load float, float* %292, align 4
  %294 = getelementptr [12 x float], [12 x float]* %8, i32 0, i32 %273
  %295 = load float, float* %294, align 4
  %296 = getelementptr [12 x float], [12 x float]* %13, i32 0, i32 %269
  store float 7.000000e+00, float* %296, align 4
  %297 = load float, float* %192, align 4
  %298 = load float, float* %193, align 4
  %299 = load float, float* %194, align 4
  %300 = load float, float* %195, align 4
  %301 = load float, float* %196, align 4
  %302 = load float, float* %197, align 4
  %303 = load float, float* %198, align 4
  %304 = load float, float* %199, align 4
  %305 = load float, float* %200, align 4
  %306 = load float, float* %201, align 4
  %307 = load float, float* %202, align 4
  %308 = load float, float* %203, align 4
  %309 = load float, float* %204, align 4
  %310 = load float, float* %205, align 4
  %311 = load float, float* %206, align 4
  %312 = load float, float* %207, align 4
  %313 = load float, float* %208, align 4
  %314 = load float, float* %209, align 4
  %315 = load float, float* %210, align 4
  %316 = load float, float* %211, align 4
  %317 = load float, float* %212, align 4
  %318 = load float, float* %213, align 4
  %319 = load float, float* %214, align 4
  %320 = load float, float* %215, align 4
  %321 = load float, float* %216, align 4
  %322 = load float, float* %217, align 4
  %323 = load float, float* %218, align 4
  %324 = load float, float* %219, align 4
  %325 = load float, float* %220, align 4
  %326 = load float, float* %221, align 4
  %327 = load float, float* %147, align 4
  %328 = load float, float* %148, align 4
  %329 = load float, float* %149, align 4
  %330 = load float, float* %150, align 4
  %331 = load float, float* %151, align 4
  %332 = load float, float* %152, align 4
  %333 = load float, float* %153, align 4
  %334 = load float, float* %154, align 4
  %335 = load float, float* %155, align 4
  %336 = load float, float* %156, align 4
  %337 = load float, float* %157, align 4
  %338 = load float, float* %158, align 4
  %339 = load float, float* %159, align 4
  %340 = load float, float* %160, align 4
  %341 = load float, float* %161, align 4
  %342 = load float, float* %162, align 4
  %343 = load float, float* %163, align 4
  %344 = load float, float* %164, align 4
  %345 = load float, float* %165, align 4
  %346 = load float, float* %166, align 4
  %347 = load float, float* %167, align 4
  %348 = load float, float* %168, align 4
  %349 = load float, float* %169, align 4
  %350 = load float, float* %170, align 4
  %351 = load float, float* %171, align 4
  %352 = load float, float* %172, align 4
  %353 = load float, float* %173, align 4
  %354 = load float, float* %174, align 4
  %355 = load float, float* %175, align 4
  %356 = load float, float* %176, align 4
  %357 = load float, float* %177, align 4
  %358 = load float, float* %178, align 4
  %359 = load float, float* %179, align 4
  %360 = load float, float* %180, align 4
  %361 = load float, float* %181, align 4
  %362 = load float, float* %182, align 4
  %363 = load float, float* %183, align 4
  %364 = load float, float* %184, align 4
  %365 = load float, float* %185, align 4
  %366 = load float, float* %186, align 4
  %367 = load float, float* %187, align 4
  %368 = load float, float* %188, align 4
  %369 = load i32, i32* %189, align 4
  %370 = load i32, i32* %190, align 4
  %371 = load i32, i32* %191, align 4
  %372 = insertelement <6 x float> zeroinitializer, float %327, i32 0
  %373 = insertelement <6 x float> %372, float %328, i32 1
  %374 = insertelement <6 x float> %373, float %329, i32 2
  %375 = insertelement <6 x float> %374, float %330, i32 3
  %376 = insertelement <6 x float> %375, float %331, i32 4
  %377 = insertelement <6 x float> %376, float %332, i32 5
  store <6 x float> %377, <6 x float>* %78, align 4
  %378 = insertelement <6 x float> zeroinitializer, float %333, i32 0
  %379 = insertelement <6 x float> %378, float %334, i32 1
  %380 = insertelement <6 x float> %379, float %335, i32 2
  %381 = insertelement <6 x float> %380, float %336, i32 3
  %382 = insertelement <6 x float> %381, float %337, i32 4
  %383 = insertelement <6 x float> %382, float %338, i32 5
  store <6 x float> %383, <6 x float>* %87, align 4
  %384 = insertelement <6 x float> zeroinitializer, float %339, i32 0
  %385 = insertelement <6 x float> %384, float %342, i32 1
  %386 = insertelement <6 x float> %385, float %340, i32 2
  %387 = insertelement <6 x float> %386, float %343, i32 3
  %388 = insertelement <6 x float> %387, float %341, i32 4
  %389 = insertelement <6 x float> %388, float %344, i32 5
  store <6 x float> %389, <6 x float>* %96, align 4
  store i32 %105, i32* %104, align 4
  %390 = insertelement <6 x float> zeroinitializer, float %345, i32 0
  %391 = insertelement <6 x float> %390, float %346, i32 1
  %392 = insertelement <6 x float> %391, float %347, i32 2
  %393 = insertelement <6 x float> %392, float %348, i32 3
  %394 = insertelement <6 x float> %393, float %349, i32 4
  %395 = insertelement <6 x float> %394, float %350, i32 5
  store <6 x float> %395, <6 x float>* %107, align 4
  %396 = insertelement <6 x float> zeroinitializer, float %351, i32 0
  %397 = insertelement <6 x float> %396, float %352, i32 1
  %398 = insertelement <6 x float> %397, float %353, i32 2
  %399 = insertelement <6 x float> %398, float %354, i32 3
  %400 = insertelement <6 x float> %399, float %355, i32 4
  %401 = insertelement <6 x float> %400, float %356, i32 5
  store <6 x float> %401, <6 x float>* %116, align 4
  %402 = insertelement <6 x float> zeroinitializer, float %357, i32 0
  %403 = insertelement <6 x float> %402, float %360, i32 1
  %404 = insertelement <6 x float> %403, float %358, i32 2
  %405 = insertelement <6 x float> %404, float %361, i32 3
  %406 = insertelement <6 x float> %405, float %359, i32 4
  %407 = insertelement <6 x float> %406, float %362, i32 5
  store <6 x float> %407, <6 x float>* %125, align 4
  %408 = insertelement <6 x float> zeroinitializer, float %363, i32 0
  %409 = insertelement <6 x float> %408, float %366, i32 1
  %410 = insertelement <6 x float> %409, float %364, i32 2
  %411 = insertelement <6 x float> %410, float %367, i32 3
  %412 = insertelement <6 x float> %411, float %365, i32 4
  %413 = insertelement <6 x float> %412, float %368, i32 5
  store <6 x float> %413, <6 x float>* %134, align 4
  %414 = insertelement <3 x i32> zeroinitializer, i32 %369, i32 0
  %415 = insertelement <3 x i32> %414, i32 %370, i32 1
  %416 = insertelement <3 x i32> %415, i32 %371, i32 2
  store <3 x i32> %416, <3 x i32>* %142, align 4
  %417 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 0
  %418 = load float, float* %417, align 4
  %419 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 1
  %420 = load float, float* %419, align 4
  %421 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 2
  %422 = load float, float* %421, align 4
  %423 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 3
  %424 = load float, float* %423, align 4
  %425 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 4
  %426 = load float, float* %425, align 4
  %427 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 5
  %428 = load float, float* %427, align 4
  %429 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 6
  %430 = load float, float* %429, align 4
  %431 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 7
  %432 = load float, float* %431, align 4
  %433 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 8
  %434 = load float, float* %433, align 4
  %435 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 9
  %436 = load float, float* %435, align 4
  %437 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 10
  %438 = load float, float* %437, align 4
  %439 = getelementptr [12 x float], [12 x float]* %11, i32 0, i32 11
  %440 = load float, float* %439, align 4
  %441 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 0
  %442 = load float, float* %441, align 4
  %443 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 1
  %444 = load float, float* %443, align 4
  %445 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 2
  %446 = load float, float* %445, align 4
  %447 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 3
  %448 = load float, float* %447, align 4
  %449 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 4
  %450 = load float, float* %449, align 4
  %451 = getelementptr [6 x float], [6 x float]* %12, i32 0, i32 5
  %452 = load float, float* %451, align 4
  %453 = getelementptr %struct.Part, %struct.Part* %3, i32 0, i32 0, i32 0
  %454 = bitcast %class.matrix.float.2.3* %453 to <6 x float>*
  %455 = insertelement <6 x float> zeroinitializer, float %418, i32 0
  %456 = insertelement <6 x float> %455, float %420, i32 1
  %457 = insertelement <6 x float> %456, float %422, i32 2
  %458 = insertelement <6 x float> %457, float %424, i32 3
  %459 = insertelement <6 x float> %458, float %426, i32 4
  %460 = insertelement <6 x float> %459, float %428, i32 5
  store <6 x float> %460, <6 x float>* %454, align 4
  %461 = getelementptr %struct.Part, %struct.Part* %3, i32 0, i32 0, i32 1
  %462 = bitcast %class.matrix.float.2.3* %461 to <6 x float>*
  %463 = insertelement <6 x float> zeroinitializer, float %430, i32 0
  %464 = insertelement <6 x float> %463, float %432, i32 1
  %465 = insertelement <6 x float> %464, float %434, i32 2
  %466 = insertelement <6 x float> %465, float %436, i32 3
  %467 = insertelement <6 x float> %466, float %438, i32 4
  %468 = insertelement <6 x float> %467, float %440, i32 5
  store <6 x float> %468, <6 x float>* %462, align 4
  %469 = getelementptr %struct.Part, %struct.Part* %3, i32 0, i32 1
  %470 = bitcast %class.matrix.float.2.3* %469 to <6 x float>*
  %471 = insertelement <6 x float> zeroinitializer, float %442, i32 0
  %472 = insertelement <6 x float> %471, float %448, i32 1
  %473 = insertelement <6 x float> %472, float %444, i32 2
  %474 = insertelement <6 x float> %473, float %450, i32 3
  %475 = insertelement <6 x float> %474, float %446, i32 4
  %476 = insertelement <6 x float> %475, float %452, i32 5
  store <6 x float> %476, <6 x float>* %470, align 4
  %477 = getelementptr %struct.Part, %struct.Part* %3, i32 0, i32 2
  store i32 %105, i32* %477, align 4
  %478 = getelementptr %struct.Whole, %struct.Whole* %0, i32 0, i32 0, i32 0, i32 0
  %479 = bitcast %class.matrix.float.2.3* %478 to <6 x float>*
  %480 = insertelement <6 x float> zeroinitializer, float %297, i32 0
  %481 = insertelement <6 x float> %480, float %298, i32 1
  %482 = insertelement <6 x float> %481, float %299, i32 2
  %483 = insertelement <6 x float> %482, float %300, i32 3
  %484 = insertelement <6 x float> %483, float %301, i32 4
  %485 = insertelement <6 x float> %484, float %302, i32 5
  store <6 x float> %485, <6 x float>* %479, align 4
  %486 = getelementptr %struct.Whole, %struct.Whole* %0, i32 0, i32 0, i32 0, i32 1
  %487 = bitcast %class.matrix.float.2.3* %486 to <6 x float>*
  %488 = insertelement <6 x float> zeroinitializer, float %303, i32 0
  %489 = insertelement <6 x float> %488, float %304, i32 1
  %490 = insertelement <6 x float> %489, float %305, i32 2
  %491 = insertelement <6 x float> %490, float %306, i32 3
  %492 = insertelement <6 x float> %491, float %307, i32 4
  %493 = insertelement <6 x float> %492, float %308, i32 5
  store <6 x float> %493, <6 x float>* %487, align 4
  %494 = getelementptr %struct.Whole, %struct.Whole* %0, i32 0, i32 0, i32 1
  %495 = bitcast %class.matrix.float.2.3* %494 to <6 x float>*
  %496 = insertelement <6 x float> zeroinitializer, float %285, i32 0
  %497 = insertelement <6 x float> %496, float %290, i32 1
  %498 = insertelement <6 x float> %497, float %286, i32 2
  %499 = insertelement <6 x float> %498, float %293, i32 3
  %500 = insertelement <6 x float> %499, float %287, i32 4
  %501 = insertelement <6 x float> %500, float %295, i32 5
  store <6 x float> %501, <6 x float>* %495, align 4
  %502 = getelementptr %struct.Whole, %struct.Whole* %0, i32 0, i32 0, i32 2
  store i32 %35, i32* %502, align 4
  %503 = getelementptr %struct.Whole, %struct.Whole* %0, i32 0, i32 1, i32 0
  %504 = bitcast %class.matrix.float.2.3* %503 to <6 x float>*
  %505 = insertelement <6 x float> zeroinitializer, float %309, i32 0
  %506 = insertelement <6 x float> %505, float %310, i32 1
  %507 = insertelement <6 x float> %506, float %311, i32 2
  %508 = insertelement <6 x float> %507, float %312, i32 3
  %509 = insertelement <6 x float> %508, float %313, i32 4
  %510 = insertelement <6 x float> %509, float %314, i32 5
  store <6 x float> %510, <6 x float>* %504, align 4
  %511 = getelementptr %struct.Whole, %struct.Whole* %0, i32 0, i32 1, i32 1
  %512 = bitcast %class.matrix.float.2.3* %511 to <6 x float>*
  %513 = insertelement <6 x float> zeroinitializer, float %315, i32 0
  %514 = insertelement <6 x float> %513, float %316, i32 1
  %515 = insertelement <6 x float> %514, float %317, i32 2
  %516 = insertelement <6 x float> %515, float %318, i32 3
  %517 = insertelement <6 x float> %516, float %319, i32 4
  %518 = insertelement <6 x float> %517, float %320, i32 5
  store <6 x float> %518, <6 x float>* %512, align 4
  %519 = getelementptr %struct.Whole, %struct.Whole* %0, i32 0, i32 2, i32 0
  %520 = bitcast %class.matrix.float.2.3* %519 to <6 x float>*
  %521 = insertelement <6 x float> zeroinitializer, float %57, i32 0
  %522 = insertelement <6 x float> %521, float %58, i32 1
  %523 = insertelement <6 x float> %522, float %59, i32 2
  %524 = insertelement <6 x float> %523, float %60, i32 3
  %525 = insertelement <6 x float> %524, float %61, i32 4
  %526 = insertelement <6 x float> %525, float %62, i32 5
  store <6 x float> %526, <6 x float>* %520, align 4
  %527 = getelementptr %struct.Whole, %struct.Whole* %0, i32 0, i32 2, i32 1
  %528 = bitcast %class.matrix.float.2.3* %527 to <6 x float>*
  %529 = insertelement <6 x float> zeroinitializer, float %321, i32 0
  %530 = insertelement <6 x float> %529, float %324, i32 1
  %531 = insertelement <6 x float> %530, float %322, i32 2
  %532 = insertelement <6 x float> %531, float %325, i32 3
  %533 = insertelement <6 x float> %532, float %323, i32 4
  %534 = insertelement <6 x float> %533, float %326, i32 5
  store <6 x float> %534, <6 x float>* %528, align 4
  %535 = getelementptr %struct.Whole, %struct.Whole* %0, i32 0, i32 3
  %536 = insertelement <3 x i32> zeroinitializer, i32 %74, i32 0
  %537 = insertelement <3 x i32> %536, i32 %75, i32 1
  %538 = insertelement <3 x i32> %537, i32 %76, i32 2
  store <3 x i32> %538, <3 x i32>* %535, align 4
  ret void
}

; Function Attrs: nounwind
define void @"\01?lists@@YA$$BY01V?$matrix@M$01$02@@Y01V1@Y01$$CAV1@H@Z"([2 x %class.matrix.float.2.3]* noalias nocapture sret %0, [2 x %class.matrix.float.2.3]* nocapture readonly %1, [2 x %class.matrix.float.2.3]* noalias nocapture %2, i32 %3) #2 {
  %5 = alloca [12 x float], align 4
  %6 = alloca [12 x float], align 4
  %7 = getelementptr [2 x %class.matrix.float.2.3], [2 x %class.matrix.float.2.3]* %1, i32 0, i32 0
  %8 = bitcast %class.matrix.float.2.3* %7 to <6 x float>*
  %9 = load <6 x float>, <6 x float>* %8, align 4
  %10 = extractelement <6 x float> %9, i32 0
  %11 = extractelement <6 x float> %9, i32 1
  %12 = extractelement <6 x float> %9, i32 2
  %13 = getelementptr [2 x %class.matrix.float.2.3], [2 x %class.matrix.float.2.3]* %1, i32 0, i32 1
  %14 = bitcast %class.matrix.float.2.3* %13 to <6 x float>*
  %15 = load <6 x float>, <6 x float>* %14, align 4
  %16 = extractelement <6 x float> %15, i32 0
  %17 = extractelement <6 x float> %15, i32 1
  %18 = extractelement <6 x float> %15, i32 2
  %19 = extractelement <6 x float> %15, i32 3
  %20 = extractelement <6 x float> %15, i32 4
  %21 = extractelement <6 x float> %15, i32 5
  %22 = getelementptr [2 x %class.matrix.float.2.3], [2 x %class.matrix.float.2.3]* %2, i32 0, i32 0
  %23 = bitcast %class.matrix.float.2.3* %22 to <6 x float>*
  %24 = load <6 x float>, <6 x float>* %23, align 4
  %25 = extractelement <6 x float> %24, i32 0
  %26 = extractelement <6 x float> %24, i32 1
  %27 = extractelement <6 x float> %24, i32 2
  %28 = extractelement <6 x float> %24, i32 3
  %29 = extractelement <6 x float> %24, i32 4
  %30 = extractelement <6 x float> %24, i32 5
  %31 = getelementptr [2 x %class.matrix.float.2.3], [2 x %class.matrix.float.2.3]* %2, i32 0, i32 1
  %32 = bitcast %class.matrix.float.2.3* %31 to <6 x float>*
  %33 = load <6 x float>, <6 x float>* %32, align 4
  %34 = extractelement <6 x float> %33, i32 0
  %35 = extractelement <6 x float> %33, i32 1
  %36 = extractelement <6 x float> %33, i32 2
  %37 = extractelement <6 x float> %33, i32 3
  %38 = extractelement <6 x float> %33, i32 4
  %39 = extractelement <6 x float> %33, i32 5
  %40 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 0
  store float %25, float* %40, align 4
  %41 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 1
  store float %27, float* %41, align 4
  %42 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 2
  store float %29, float* %42, align 4
  %43 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 3
  store float %26, float* %43, align 4
  %44 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 4
  store float %28, float* %44, align 4
  %45 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 5
  store float %30, float* %45, align 4
  %46 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 6
  store float %34, float* %46, align 4
  %47 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 7
  store float %36, float* %47, align 4
  %48 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 8
  store float %38, float* %48, align 4
  %49 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 9
  store float %35, float* %49, align 4
  %50 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 10
  store float %37, float* %50, align 4
  %51 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 11
  store float %39, float* %51, align 4
  %52 = load float, float* %40, align 4
  %53 = load float, float* %41, align 4
  %54 = load float, float* %42, align 4
  %55 = load float, float* %43, align 4
  %56 = load float, float* %44, align 4
  %57 = load float, float* %45, align 4
  %58 = load float, float* %46, align 4
  %59 = load float, float* %47, align 4
  %60 = load float, float* %48, align 4
  %61 = load float, float* %49, align 4
  %62 = load float, float* %50, align 4
  %63 = load float, float* %51, align 4
  %64 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 0
  store float %52, float* %64, align 4
  %65 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 1
  store float %53, float* %65, align 4
  %66 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 2
  store float %54, float* %66, align 4
  %67 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 3
  store float %55, float* %67, align 4
  %68 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 4
  store float %56, float* %68, align 4
  %69 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 5
  store float %57, float* %69, align 4
  %70 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 6
  store float %58, float* %70, align 4
  %71 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 7
  store float %59, float* %71, align 4
  %72 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 8
  store float %60, float* %72, align 4
  %73 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 9
  store float %61, float* %73, align 4
  %74 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 10
  store float %62, float* %74, align 4
  %75 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 11
  store float %63, float* %75, align 4
  %76 = mul i32 %3, 6
  %77 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 %76
  store float %16, float* %77, align 4
  %78 = add i32 %76, 1
  %79 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 %78
  store float %17, float* %79, align 4
  %80 = add i32 %76, 2
  %81 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 %80
  store float %18, float* %81, align 4
  %82 = add i32 %76, 3
  %83 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 %82
  store float %19, float* %83, align 4
  %84 = add i32 %76, 4
  %85 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 %84
  store float %20, float* %85, align 4
  %86 = add i32 %76, 5
  %87 = getelementptr [12 x float], [12 x float]* %5, i32 0, i32 %86
  store float %21, float* %87, align 4
  %88 = icmp eq i32 %3, 0
  %89 = select i1 %88, float %10, float %16
  %90 = select i1 %88, float %11, float %17
  %91 = select i1 %88, float %12, float %18
  %92 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 %82
  store float %89, float* %92, align 4
  %93 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 %84
  store float %90, float* %93, align 4
  %94 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 %86
  store float %91, float* %94, align 4
  %95 = load float, float* %64, align 4
  %96 = load float, float* %65, align 4
  %97 = load float, float* %66, align 4
  %98 = load float, float* %67, align 4
  %99 = load float, float* %68, align 4
  %100 = load float, float* %69, align 4
  %101 = load float, float* %70, align 4
  %102 = load float, float* %71, align 4
  %103 = load float, float* %72, align 4
  %104 = load float, float* %73, align 4
  %105 = load float, float* %74, align 4
  %106 = load float, float* %75, align 4
  %107 = load float, float* %40, align 4
  %108 = load float, float* %41, align 4
  %109 = load float, float* %42, align 4
  %110 = load float, float* %43, align 4
  %111 = load float, float* %44, align 4
  %112 = load float, float* %45, align 4
  %113 = load float, float* %46, align 4
  %114 = load float, float* %47, align 4
  %115 = load float, float* %48, align 4
  %116 = load float, float* %49, align 4
  %117 = load float, float* %50, align 4
  %118 = load float, float* %51, align 4
  %119 = insertelement <6 x float> zeroinitializer, float %107, i32 0
  %120 = insertelement <6 x float> %119, float %110, i32 1
  %121 = insertelement <6 x float> %120, float %108, i32 2
  %122 = insertelement <6 x float> %121, float %111, i32 3
  %123 = insertelement <6 x float> %122, float %109, i32 4
  %124 = insertelement <6 x float> %123, float %112, i32 5
  store <6 x float> %124, <6 x float>* %23, align 4
  %125 = insertelement <6 x float> zeroinitializer, float %113, i32 0
  %126 = insertelement <6 x float> %125, float %116, i32 1
  %127 = insertelement <6 x float> %126, float %114, i32 2
  %128 = insertelement <6 x float> %127, float %117, i32 3
  %129 = insertelement <6 x float> %128, float %115, i32 4
  %130 = insertelement <6 x float> %129, float %118, i32 5
  store <6 x float> %130, <6 x float>* %32, align 4
  %131 = getelementptr [2 x %class.matrix.float.2.3], [2 x %class.matrix.float.2.3]* %0, i32 0, i32 0
  %132 = bitcast %class.matrix.float.2.3* %131 to <6 x float>*
  %133 = insertelement <6 x float> zeroinitializer, float %95, i32 0
  %134 = insertelement <6 x float> %133, float %96, i32 1
  %135 = insertelement <6 x float> %134, float %97, i32 2
  %136 = insertelement <6 x float> %135, float %98, i32 3
  %137 = insertelement <6 x float> %136, float %99, i32 4
  %138 = insertelement <6 x float> %137, float %100, i32 5
  store <6 x float> %138, <6 x float>* %132, align 4
  %139 = getelementptr [2 x %class.matrix.float.2.3], [2 x %class.matrix.float.2.3]* %0, i32 0, i32 1
  %140 = bitcast %class.matrix.float.2.3* %139 to <6 x float>*
  %141 = insertelement <6 x float> zeroinitializer, float %101, i32 0
  %142 = insertelement <6 x float> %141, float %102, i32 1
  %143 = insertelement <6 x float> %142, float %103, i32 2
  %144 = insertelement <6 x float> %143, float %104, i32 3
  %145 = insertelement <6 x float> %144, float %105, i32 4
  %146 = insertelement <6 x float> %145, float %106, i32 5
  store <6 x float> %146, <6 x float>* %140, align 4
  ret void
}

; Function Attrs: nounwind
define <3 x i32> @"\01?plain@@YA?AV?$vector@H$02@@V1@AIAV?$vector@H$01@@@Z"(<3 x i32> %0, <2 x i32>* noalias nocapture dereferenceable(8) %1) #3 {
  %3 = alloca [2 x i32], align 4
  %4 = extractelement <3 x i32> %0, i32 0
  %5 = extractelement <3 x i32> %0, i32 1
  %6 = extractelement <3 x i32> %0, i32 2
  %7 = load <2 x i32>, <2 x i32>* %1, align 4
  %8 = extractelement <2 x i32> %7, i32 0
  %9 = extractelement <2 x i32> %7, i32 1
  %10 = getelementptr [2 x i32], [2 x i32]* %3, i32 0, i32 0
  store i32 %8, i32* %10, align 4
  %11 = getelementptr [2 x i32], [2 x i32]* %3, i32 0, i32 1
  store i32 %9, i32* %11, align 4
  %12 = load i32, i32* %10, align 4
  %13 = add i32 %12, %5
  store i32 %13, i32* %10, align 4
  %14 = load i32, i32* %10, align 4
  %15 = load i32, i32* %11, align 4
  %16 = add i32 %6, %14
  %17 = add i32 %5, %15
  %18 = add i32 %4, %14
  %19 = load i32, i32* %10, align 4
  %20 = load i32, i32* %11, align 4
  %21 = insertelement <2 x i32> zeroinitializer, i32 %19, i32 0
  %22 = insertelement <2 x i32> %21, i32 %20, i32 1
  store <2 x i32> %22, <2 x i32>* %1, align 4
  %23 = insertelement <3 x i32> zeroinitializer, i32 %16, i32 0
  %24 = insertelement <3 x i32> %23, i32 %17, i32 1
  %25 = insertelement <3 x i32> %24, i32 %18, i32 2
  ret <3 x i32> %25
}

attributes #0 = { nounwind }
attributes #1 = { nounwind }
attributes #2 = { nounwind }
attributes #3 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.entryPoints = !{!4}

!0 = !{!"slag"}
!1 = !{i32 1, i32 6}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 6}
!4 = !{null, !"", null, null, null}
