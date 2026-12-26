target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<float>" = type { float }
%dx.types.Handle = type { i8* }

@corner = internal unnamed_addr constant [9 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00, float 5.000000e+00, float 6.000000e+00, float 7.000000e+00, float 9.000000e+00, float 1.000000e+01, float 1.100000e+01], align 4
@row = internal unnamed_addr constant [3 x float] [float 5.000000e+00, float 6.000000e+00, float 7.000000e+00], align 4
@table = internal unnamed_addr constant [6 x float] [float 0.000000e+00, float 1.000000e+00, float 4.000000e+00, float 9.000000e+00, float -1.000000e+00, float 2.500000e+01], align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #2

define void @fill() {
  %1 = alloca [3 x float], align 4
  %2 = alloca [4 x float], align 4
  %3 = getelementptr [3 x float], [3 x float]* %1, i32 0, i32 0
  store float 6.000000e+00, float* %3, align 4
  %4 = getelementptr [3 x float], [3 x float]* %1, i32 0, i32 1
  store float 4.000000e+00, float* %4, align 4
  %5 = getelementptr [3 x float], [3 x float]* %1, i32 0, i32 2
  store float 4.000000e+00, float* %5, align 4
  %6 = getelementptr [4 x float], [4 x float]* %2, i32 0, i32 0
  store float 2.000000e+00, float* %6, align 4
  %7 = getelementptr [4 x float], [4 x float]* %2, i32 0, i32 1
  store float 0.000000e+00, float* %7, align 4
  %8 = getelementptr [4 x float], [4 x float]* %2, i32 0, i32 2
  store float 2.000000e+00, float* %8, align 4
  %9 = getelementptr [4 x float], [4 x float]* %2, i32 0, i32 3
  store float 2.000000e+00, float* %9, align 4
  %10 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %11 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %12 = urem i32 %11, 3
  %13 = getelementptr [3 x float], [3 x float]* %1, i32 0, i32 %12
  %14 = load float, float* %13, align 4
  %15 = mul i32 %12, 3
  %16 = add i32 %15, 2
  %17 = getelementptr [9 x float], [9 x float]* @corner, i32 0, i32 %16
  %18 = load float, float* %17, align 4
  %19 = fadd fast float %14, %18
  store float %19, float* %13, align 4
  %20 = mul i32 4, %11
  %21 = getelementptr [3 x float], [3 x float]* %1, i32 0, i32 1
  %22 = load float, float* %21, align 4
  %23 = and i32 %11, 1
  %24 = mul i32 %23, 2
  %25 = getelementptr [4 x float], [4 x float]* %2, i32 0, i32 %24
  %26 = load float, float* %25, align 4
  %27 = fadd fast float %22, %26
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %10, i32 %20, i32 0, float %27, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %28 = add i32 %20, 1
  %29 = getelementptr [3 x float], [3 x float]* @row, i32 0, i32 %12
  %30 = load float, float* %29, align 4
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %10, i32 %28, i32 0, float %30, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %31 = add i32 %20, 2
  %32 = urem i32 %11, 6
  %33 = getelementptr [6 x float], [6 x float]* @table, i32 0, i32 %32
  %34 = load float, float* %33, align 4
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %10, i32 %31, i32 0, float %34, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %35 = add i32 %20, 3
  %36 = sitofp i32 5 to float
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %10, i32 %35, i32 0, float %36, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{null, !5, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<float>"* undef, !"o", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{void ()* @fill, !"fill", null, !4, !9}
!9 = !{i32 0, i64 16, i32 4, !10}
!10 = !{i32 1, i32 1, i32 1}
